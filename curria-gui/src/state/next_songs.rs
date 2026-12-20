//! The library narrowed to songs that could follow the set's selected
//! song: similar, more intense or calmer, with keys that mix first.

use std::cmp::Ordering;

use curria::ListedTrack;
use curria::sets::{Direction, KeyFit, Set};

/// The song the others are compared with, and the one after it when the
/// songs must go between the two.
pub struct Comparison<'a> {
    pub from: &'a ListedTrack,
    pub direction: Direction,
    pub to: Option<&'a ListedTrack>,
}

impl Comparison<'_> {
    /// Narrow a search's hits, in their order.
    pub fn within_search(&self, hits: &[ListedTrack]) -> Vec<ListedTrack> {
        hits.iter()
            .filter(|song| self.fits(song))
            .cloned()
            .collect()
    }

    /// Every song not in the set that fits, best key match first and then
    /// closest in intensity.
    pub fn across_library(&self, library: &[ListedTrack], set: &Set) -> Vec<ListedTrack> {
        let mut songs: Vec<_> = library
            .iter()
            .filter(|song| !set.contains(song.track.id()) && self.fits(song))
            .cloned()
            .collect();
        songs.sort_by(|a, b| self.rank(a, b));
        songs
    }

    /// Between two songs, the worse of how it mixes with each.
    pub fn key_fit(&self, song: &ListedTrack) -> KeyFit {
        let fit = |other: &ListedTrack| {
            KeyFit::between(other.camelot.as_deref(), song.camelot.as_deref())
        };
        match self.to {
            Some(to) => fit(self.from).max(fit(to)),
            None => fit(self.from),
        }
    }

    fn fits(&self, song: &ListedTrack) -> bool {
        let (Some(from), Some(next)) = (overall(self.from), overall(song)) else {
            return false;
        };
        let is_either = |other: &ListedTrack| song.track.id() == other.track.id();
        if is_either(self.from) || self.to.is_some_and(is_either) {
            return false;
        }
        match self.to.and_then(overall) {
            Some(to) => goes_between(from, to, next),
            None => self.direction.fits(from, next),
        }
    }

    fn rank(&self, a: &ListedTrack, b: &ListedTrack) -> Ordering {
        self.key_fit(a)
            .cmp(&self.key_fit(b))
            .then_with(|| self.distance(a).total_cmp(&self.distance(b)))
    }

    /// From the song, or from halfway between the two.
    fn distance(&self, song: &ListedTrack) -> f32 {
        let aim = match (overall(self.from), self.to.and_then(overall)) {
            (Some(from), Some(to)) => Some((from + to) / 2.0),
            (from, _) => from,
        };
        match (aim, overall(song)) {
            (Some(aim), Some(next)) => (next - aim).abs(),
            _ => f32::INFINITY,
        }
    }
}

/// Within the two songs' intensities, or similar to either.
fn goes_between(from: f32, to: f32, next: f32) -> bool {
    let within = from.min(to) <= next && next <= from.max(to);
    let similar = |end: f32| Direction::Similar.fits(end, next);
    within || similar(from) || similar(to)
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
    use curria::sets::{Place, SetId};

    fn song(id: i64, intensity: f32, camelot: &str) -> ListedTrack {
        let mut song = listed(id, &[]);
        song.intensity = Some(IntensityCurve::new([intensity; INTENSITY_PARTS]));
        song.camelot = (!camelot.is_empty()).then(|| camelot.to_string());
        song
    }

    fn ids(songs: &[ListedTrack]) -> Vec<i64> {
        songs.iter().map(|song| song.track.id().0).collect()
    }

    fn set_with(songs: &[i64]) -> Set {
        let mut set = Set::new(SetId(1), "Friday");
        for (index, &id) in songs.iter().enumerate() {
            set.place(TrackId(id), Place::new(0, index)).unwrap();
        }
        set
    }

    #[test]
    fn between_two_songs_lists_songs_of_intensity_between_them_that_mix_with_both() {
        let from = song(1, 30.0, "8A");
        let to = song(2, 70.0, "9A");
        let library = vec![
            from.clone(),
            to.clone(),
            song(3, 50.0, "3B"),
            song(4, 55.0, "8A"),
            song(5, 95.0, "8A"),
        ];
        let comparison = Comparison {
            from: &from,
            direction: Direction::Similar,
            to: Some(&to),
        };

        let listed = comparison.across_library(&library, &set_with(&[1, 2]));

        assert_eq!(ids(&listed), [4, 3]);
    }

    #[test]
    fn calmer_without_a_search_lists_calmer_songs_outside_the_set_best_key_first() {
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
            to: None,
        };

        let listed = comparison.across_library(&library, &set_with(&[1, 6]));

        assert_eq!(ids(&listed), [3, 4, 2]);
    }

    #[test]
    fn similar_within_a_search_keeps_the_search_order() {
        let from = song(1, 50.0, "8A");
        let hits = vec![song(2, 54.0, ""), song(3, 80.0, "8A"), song(4, 47.0, "8A")];
        let comparison = Comparison {
            from: &from,
            direction: Direction::Similar,
            to: None,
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
            to: None,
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
            to: None,
        };

        assert_eq!(
            ids(&comparison.across_library(&library, &set_with(&[1]))),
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
            to: None,
        };

        assert_eq!(
            ids(&comparison.across_library(&library, &set_with(&[1]))),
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
            to: None,
        };

        assert!(comparison.within_search(&[unmeasured]).is_empty());
    }
}
