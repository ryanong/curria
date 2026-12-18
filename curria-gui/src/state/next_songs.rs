//! The library narrowed to songs that could follow the journey's selected
//! song: similar, more intense or calmer, with keys that mix first.

use std::cmp::Ordering;

use curria::ListedTrack;
use curria::journeys::{Direction, Journey, KeyFit};

/// The song the others are compared with.
pub struct Comparison<'a> {
    pub from: &'a ListedTrack,
    pub direction: Direction,
}

impl Comparison<'_> {
    /// Narrow a search's hits, in their order.
    pub fn within_search(&self, hits: &[ListedTrack]) -> Vec<ListedTrack> {
        hits.iter()
            .filter(|song| self.fits(song))
            .cloned()
            .collect()
    }

    /// Every song not in the journey that fits, best key match first and then
    /// closest in intensity.
    pub fn across_library(&self, library: &[ListedTrack], journey: &Journey) -> Vec<ListedTrack> {
        let mut songs: Vec<_> = library
            .iter()
            .filter(|song| !journey.contains(song.track.id()) && self.fits(song))
            .cloned()
            .collect();
        songs.sort_by(|a, b| self.rank(a, b));
        songs
    }

    pub fn key_fit(&self, song: &ListedTrack) -> KeyFit {
        KeyFit::between(self.from.camelot.as_deref(), song.camelot.as_deref())
    }

    fn fits(&self, song: &ListedTrack) -> bool {
        let (Some(from), Some(next)) = (overall(self.from), overall(song)) else {
            return false;
        };
        song.track.id() != self.from.track.id() && self.direction.fits(from, next)
    }

    fn rank(&self, a: &ListedTrack, b: &ListedTrack) -> Ordering {
        self.key_fit(a)
            .cmp(&self.key_fit(b))
            .then_with(|| self.distance(a).total_cmp(&self.distance(b)))
    }

    fn distance(&self, song: &ListedTrack) -> f32 {
        match (overall(self.from), overall(song)) {
            (Some(from), Some(next)) => (next - from).abs(),
            _ => f32::INFINITY,
        }
    }
}

fn overall(song: &ListedTrack) -> Option<f32> {
    song.intensity.map(|curve| curve.overall())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::listed;
    use curria::IntensityCurve;
    use curria::catalog::TrackId;
    use curria::features::INTENSITY_PARTS;
    use curria::journeys::{JourneyId, Place};

    fn song(id: i64, intensity: f32, camelot: &str) -> ListedTrack {
        let mut song = listed(id, &[]);
        song.intensity = Some(IntensityCurve::new([intensity; INTENSITY_PARTS]));
        song.camelot = (!camelot.is_empty()).then(|| camelot.to_string());
        song
    }

    fn ids(songs: &[ListedTrack]) -> Vec<i64> {
        songs.iter().map(|song| song.track.id().0).collect()
    }

    fn journey_with(songs: &[i64]) -> Journey {
        let mut journey = Journey::new(JourneyId(1), "Friday");
        for (index, &id) in songs.iter().enumerate() {
            journey.place(TrackId(id), Place::new(0, index)).unwrap();
        }
        journey
    }

    #[test]
    fn calmer_without_a_search_lists_calmer_songs_outside_the_journey_best_key_first() {
        let from = song(1, 50.0, "8A");
        let library = vec![
            from.clone(),
            song(2, 30.0, "3B"),
            song(3, 40.0, "8A"),
            song(4, 20.0, "9A"),
            song(5, 60.0, "8A"),
            song(6, 35.0, "8A"),
        ];
        let comparison = Comparison {
            from: &from,
            direction: Direction::Calmer,
        };

        let listed = comparison.across_library(&library, &journey_with(&[1, 6]));

        assert_eq!(ids(&listed), [3, 4, 2]);
    }

    #[test]
    fn similar_within_a_search_keeps_the_search_order() {
        let from = song(1, 50.0, "8A");
        let hits = vec![song(2, 54.0, ""), song(3, 80.0, "8A"), song(4, 47.0, "8A")];
        let comparison = Comparison {
            from: &from,
            direction: Direction::Similar,
        };

        assert_eq!(ids(&comparison.within_search(&hits)), [2, 4]);
    }

    #[test]
    fn more_intense_within_a_search_keeps_only_more_intense_hits() {
        let from = song(1, 50.0, "8A");
        let hits = vec![song(2, 54.0, ""), song(3, 80.0, "8A")];
        let comparison = Comparison {
            from: &from,
            direction: Direction::MoreIntense,
        };

        assert_eq!(ids(&comparison.within_search(&hits)), [3]);
    }

    #[test]
    fn more_intense_without_a_search_lists_only_more_intense_songs() {
        let from = song(1, 50.0, "8A");
        let library = vec![song(2, 54.0, ""), song(3, 80.0, ""), song(4, 70.0, "")];
        let comparison = Comparison {
            from: &from,
            direction: Direction::MoreIntense,
        };

        assert_eq!(
            ids(&comparison.across_library(&library, &journey_with(&[1]))),
            [4, 3]
        );
    }

    #[test]
    fn similar_without_a_search_puts_closest_first_when_keys_say_nothing() {
        let from = song(1, 50.0, "");
        let library = vec![song(2, 55.0, ""), song(3, 49.0, ""), song(4, 70.0, "")];
        let comparison = Comparison {
            from: &from,
            direction: Direction::Similar,
        };

        assert_eq!(
            ids(&comparison.across_library(&library, &journey_with(&[1]))),
            [3, 2]
        );
    }

    #[test]
    fn a_song_with_no_intensity_never_fits() {
        let from = song(1, 50.0, "8A");
        let unmeasured = listed(2, &[]);
        let comparison = Comparison {
            from: &from,
            direction: Direction::Similar,
        };

        assert!(comparison.within_search(&[unmeasured]).is_empty());
    }
}
