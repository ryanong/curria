//! What the journey panel draws: each section's songs with what the library
//! knows of them, and the length of the whole.

use curria::catalog::TrackId;
use curria::journeys::Journey;

use super::{TrackList, TrackRow};

/// How long a song of unknown length is drawn, so it can still be seen.
const UNKNOWN_LENGTH_SECS: f64 = 60.0;

pub struct JourneyView {
    pub sections: Vec<SectionView>,
}

pub struct SectionView {
    pub name: String,
    pub songs: Vec<JourneySong>,
}

pub struct JourneySong {
    pub id: TrackId,
    /// `None` when the library no longer has the song.
    pub row: Option<TrackRow>,
}

/// Songs side by side with the same tag, or none.
#[derive(Debug, Clone, PartialEq)]
pub struct TagRun {
    pub tag: Option<String>,
    pub width: f64,
}

impl JourneySong {
    pub fn tag(&self) -> Option<String> {
        Some(self.row.as_ref()?.tags.first()?.name.clone())
    }

    /// How wide the song is in the picture: as wide as it is long.
    pub fn width(&self) -> f64 {
        self.row
            .as_ref()
            .and_then(|row| row.duration_secs)
            .unwrap_or(UNKNOWN_LENGTH_SECS)
    }

    pub fn artist(&self) -> String {
        self.row
            .as_ref()
            .map(|row| row.artist.clone())
            .unwrap_or_default()
    }

    pub fn title(&self) -> String {
        self.row
            .as_ref()
            .map_or_else(|| "Missing song".to_string(), |row| row.title.clone())
    }
}

impl SectionView {
    pub fn width(&self) -> f64 {
        self.songs.iter().map(JourneySong::width).sum()
    }

    /// The section's songs in runs that share their first tag, with how
    /// wide each run is in the picture.
    pub fn tag_runs(&self) -> Vec<TagRun> {
        let mut runs: Vec<TagRun> = Vec::new();
        for song in &self.songs {
            let tag = song.tag();
            match runs.last_mut() {
                Some(run) if run.tag == tag => run.width += song.width(),
                _ => runs.push(TagRun {
                    tag,
                    width: song.width(),
                }),
            }
        }
        runs
    }

    /// "4 songs, 20 min".
    pub fn count_and_minutes(&self) -> String {
        let count = match self.songs.len() {
            1 => "1 song".to_string(),
            n => format!("{n} songs"),
        };
        format!("{count}, {}", self.minutes())
    }

    /// "20 min", from the songs whose length is known.
    pub fn minutes(&self) -> String {
        let secs: f64 = self
            .songs
            .iter()
            .filter_map(|song| song.row.as_ref()?.duration_secs)
            .sum();
        format!("{} min", (secs / 60.0).round() as u64)
    }
}

impl JourneyView {
    pub fn of(journey: &Journey, tracks: &TrackList) -> Self {
        let sections = journey
            .sections()
            .iter()
            .map(|section| SectionView {
                name: section.name.clone(),
                songs: section
                    .songs
                    .iter()
                    .map(|&id| JourneySong {
                        id,
                        row: tracks.find(id).map(TrackRow::of),
                    })
                    .collect(),
            })
            .collect();
        Self { sections }
    }

    /// "14 songs, 1 h 2 min".
    pub fn totals(&self) -> String {
        let songs: Vec<_> = self.sections.iter().flat_map(|s| &s.songs).collect();
        let secs: f64 = songs
            .iter()
            .filter_map(|song| song.row.as_ref()?.duration_secs)
            .sum();
        let minutes = (secs / 60.0).round() as u64;
        let count = match songs.len() {
            1 => "1 song".to_string(),
            n => format!("{n} songs"),
        };
        format!("{count}, {} h {} min", minutes / 60, minutes % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::{listed, with_fit};
    use crate::workers::RequestId;
    use curria::journeys::{JourneyId, Place};

    fn tracks_lasting(lengths: &[(i64, f64)]) -> TrackList {
        let tracks = lengths
            .iter()
            .map(|&(id, secs)| {
                let mut track = listed(id, &[]);
                track.track.source.duration_secs = Some(secs);
                track
            })
            .collect();
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.receive(RequestId(1), tracks);
        list
    }

    fn journey_of(songs: &[i64]) -> Journey {
        let mut journey = Journey::new(JourneyId(1), "Friday");
        for (index, &song) in songs.iter().enumerate() {
            journey.place(TrackId(song), Place::new(0, index)).unwrap();
        }
        journey
    }

    #[test]
    fn a_six_minute_song_is_twice_as_wide_as_a_three_minute_one() {
        let tracks = tracks_lasting(&[(1, 180.0), (2, 360.0)]);

        let view = JourneyView::of(&journey_of(&[1, 2]), &tracks);

        let songs = &view.sections[0].songs;
        assert_eq!(songs[1].width(), 2.0 * songs[0].width());
    }

    #[test]
    fn neighbouring_songs_with_one_tag_make_one_run() {
        let mut tracks = vec![
            with_fit(listed(1, &[]), "FLOWING", 5),
            with_fit(listed(2, &[]), "FLOWING", 5),
            with_fit(listed(3, &[]), "STILL", 5),
        ];
        for track in &mut tracks {
            track.track.source.duration_secs = Some(100.0);
        }
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.receive(RequestId(1), tracks);

        let view = JourneyView::of(&journey_of(&[1, 2, 3]), &list);

        let runs = view.sections[0].tag_runs();
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].width, 200.0);
    }

    #[test]
    fn the_totals_count_songs_and_their_length() {
        let tracks = tracks_lasting(&[(1, 1800.0), (2, 1920.0)]);

        let view = JourneyView::of(&journey_of(&[1, 2]), &tracks);

        assert_eq!(view.totals(), "2 songs, 1 h 2 min");
    }

    #[test]
    fn a_song_the_library_no_longer_has_is_shown_as_missing() {
        let view = JourneyView::of(&journey_of(&[7]), &TrackList::default());

        assert_eq!(view.sections[0].songs[0].title(), "Missing song");
    }
}
