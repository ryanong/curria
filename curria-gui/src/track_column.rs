use std::cmp::Ordering;

use crate::state::TrackRow;

/// Something the song list can be sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackColumn {
    Title,
    Artist,
    Tags,
    Suggestion,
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
            Self::Suggestion => "Suggestion",
            Self::Shape => "Intensity",
            Self::Key => "Key",
            Self::Tempo => "BPM",
            Self::Length => "Length",
        }
    }

    /// Words sort without regard to capitals; numbers as numbers, with songs
    /// that have no value first.
    pub fn compare(self, a: &TrackRow, b: &TrackRow) -> Ordering {
        match self {
            Self::Shape => a
                .overall_intensity()
                .partial_cmp(&b.overall_intensity())
                .unwrap_or(Ordering::Equal),
            Self::Tempo => a.bpm().partial_cmp(&b.bpm()).unwrap_or(Ordering::Equal),
            Self::Length => a
                .duration_secs
                .partial_cmp(&b.duration_secs)
                .unwrap_or(Ordering::Equal),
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
            Self::Suggestion => row
                .suggestion
                .as_ref()
                .map(|suggestion| suggestion.tag.clone())
                .unwrap_or_default(),
            Self::Key => row.key.clone(),
            Self::Shape | Self::Tempo | Self::Length => String::new(),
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
    use curria::song_tempo::ShownTempo;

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
        let mut slow = listed(1, &[]);
        slow.tempo = ShownTempo::of(Some(90.0), None);
        let mut fast = listed(2, &[]);
        fast.tempo = ShownTempo::of(Some(124.0), None);

        let order = TrackColumn::Tempo.compare(&TrackRow::of(&slow), &TrackRow::of(&fast));

        assert_eq!(order, Ordering::Less);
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
