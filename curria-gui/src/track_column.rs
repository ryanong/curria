use std::cmp::Ordering;

use crate::state::TrackRow;

/// Something the song list can be sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackColumn {
    Title,
    Artist,
    Tags,
    Shape,
    Key,
    Tempo,
    Length,
}

impl TrackColumn {
    pub fn name(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Tags => "Tags",
            Self::Shape => "Intensity",
            Self::Key => "Key",
            Self::Tempo => "BPM",
            Self::Length => "Length",
        }
    }

    /// Words sort without regard to capitals, numbers as numbers and keys
    /// round the Camelot wheel, with songs that have no value first.
    pub fn compare(self, a: &TrackRow, b: &TrackRow) -> Ordering {
        match self {
            Self::Shape => a
                .overall_intensity()
                .partial_cmp(&b.overall_intensity())
                .unwrap_or(Ordering::Equal),
            Self::Tempo => a.tempo.compare(b.tempo),
            Self::Length => a
                .duration_secs
                .partial_cmp(&b.duration_secs)
                .unwrap_or(Ordering::Equal),
            Self::Key => a.key.cmp(&b.key),
            _ => self
                .words(a)
                .to_lowercase()
                .cmp(&self.words(b).to_lowercase()),
        }
    }

    fn words(self, row: &TrackRow) -> String {
        match self {
            Self::Title => row.title.clone(),
            Self::Artist => row.artist.clone(),
            Self::Tags => row
                .tags
                .iter()
                .map(|tag| tag.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            Self::Key | Self::Shape | Self::Tempo | Self::Length => String::new(),
        }
    }
}

/// How the song list is sorted by one column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sorting {
    pub column: TrackColumn,
    pub descending: bool,
}

impl Sorting {
    /// What choosing `column` does: sort by it, then the other way round, then
    /// return to the list's own order, which for a search is best match first.
    pub fn choose(current: Option<Self>, column: TrackColumn) -> Option<Self> {
        match current {
            Some(sorting) if sorting.column == column && sorting.descending => None,
            Some(sorting) if sorting.column == column => Some(Self {
                column,
                descending: true,
            }),
            _ => Some(Self {
                column,
                descending: false,
            }),
        }
    }

    /// The mark after `column`'s heading; none when not sorted by it.
    pub fn arrow(current: Option<Self>, column: TrackColumn) -> &'static str {
        match current {
            Some(sorting) if sorting.column == column && sorting.descending => " ↓",
            Some(sorting) if sorting.column == column => " ↑",
            _ => "",
        }
    }

    pub fn compare(self, a: &TrackRow, b: &TrackRow) -> Ordering {
        let ascending = self.column.compare(a, b);
        if self.descending {
            ascending.reverse()
        } else {
            ascending
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::listed;
    use curria::song_tempo::{ShownBpm, TempoSources};

    #[test]
    fn songs_with_no_length_sort_before_those_with_one() {
        let mut long = listed(1, &[]);
        long.track.source.duration_secs = Some(300.0);
        let unknown = listed(2, &[]);

        let order = TrackColumn::Length.compare(&TrackRow::of(&unknown), &TrackRow::of(&long));

        assert_eq!(order, Ordering::Less);
    }

    #[test]
    fn songs_sort_by_tempo_as_numbers() {
        let order = TrackColumn::Tempo.compare(&at_bpm(1, 90.0), &at_bpm(2, 124.0));

        assert_eq!(order, Ordering::Less);
    }

    #[test]
    fn songs_with_no_number_sort_before_the_slowest() {
        let mut ambient = listed(2, &[]);
        ambient.tempo = ShownBpm::Ambient;
        let mut rows = [
            at_bpm(1, 40.0),
            TrackRow::of(&ambient),
            TrackRow::of(&listed(3, &[])),
        ];

        rows.sort_by(|a, b| TrackColumn::Tempo.compare(a, b));

        assert_eq!(rows.map(|row| row.id.0), [3, 2, 1]);
    }

    fn at_bpm(id: i64, bpm: f64) -> TrackRow {
        let mut song = listed(id, &[]);
        song.tempo = ShownBpm::of(TempoSources {
            file_bpm: Some(bpm),
            ..Default::default()
        });
        TrackRow::of(&song)
    }

    fn in_key(id: i64, words: &str) -> TrackRow {
        let mut song = listed(id, &[]);
        song.track.tags.key = Some(words.into());
        TrackRow::of(&song)
    }

    #[test]
    fn keys_sort_round_the_wheel_between_no_key_and_words_that_are_none() {
        let mut rows = [
            in_key(1, "atonal"),
            in_key(2, "10A"),
            in_key(3, "Cm"),
            in_key(4, "2A"),
            in_key(5, "1B"),
            TrackRow::of(&listed(6, &[])),
        ];

        rows.sort_by(|a, b| TrackColumn::Key.compare(a, b));

        assert_eq!(rows.map(|row| row.id.0), [6, 5, 4, 3, 2, 1]);
    }

    #[test]
    fn titles_sort_without_regard_to_capitals() {
        let mut lower = listed(1, &[]);
        lower.track.tags.title = Some("alpha".into());
        let mut upper = listed(2, &[]);
        upper.track.tags.title = Some("Beta".into());

        let order = TrackColumn::Title.compare(&TrackRow::of(&lower), &TrackRow::of(&upper));

        assert_eq!(order, Ordering::Less);
    }

    #[test]
    fn choosing_a_column_again_turns_it_round_and_then_restores_the_lists_own_order() {
        let ascending = Sorting::choose(None, TrackColumn::Key);
        let descending = Sorting::choose(ascending, TrackColumn::Key);
        let restored = Sorting::choose(descending, TrackColumn::Key);

        assert_eq!(
            ascending,
            Some(Sorting {
                column: TrackColumn::Key,
                descending: false
            })
        );
        assert_eq!(
            descending,
            Some(Sorting {
                column: TrackColumn::Key,
                descending: true
            })
        );
        assert_eq!(restored, None);
    }

    #[test]
    fn choosing_another_column_starts_it_ascending() {
        let by_key = Some(Sorting {
            column: TrackColumn::Key,
            descending: true,
        });

        let chosen = Sorting::choose(by_key, TrackColumn::Title);

        assert_eq!(
            chosen,
            Some(Sorting {
                column: TrackColumn::Title,
                descending: false
            })
        );
    }
}
