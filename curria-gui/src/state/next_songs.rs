//! The library narrowed to songs that could follow the set's selected
//! song, ranked by how well they fit: after it, or between it and the next.

use std::cmp::Ordering;
use std::collections::HashMap;

use curria::ListedTrack;
use curria::catalog::TrackId;
use curria::sets::{IntensityStep, KeyFit, NextMode, RankedSong, Set};

/// What a ranking was asked for: the song to go before or after and, between
/// two songs, the one after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RankingKey {
    pub selected: TrackId,
    pub mode: NextMode,
    pub next: Option<TrackId>,
}

/// How well each song not in the set fits, from the library.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranking {
    pub key: RankingKey,
    fits: HashMap<TrackId, u8>,
}

impl Ranking {
    pub fn new(key: RankingKey, ranked: &[RankedSong]) -> Self {
        let fits = ranked.iter().map(|song| (song.id, song.fit)).collect();
        Self { key, fits }
    }

    pub fn fit(&self, song: TrackId) -> Option<u8> {
        self.fits.get(&song).copied()
    }
}

/// The song the others are compared with, the one after it when the songs
/// must go between the two, and how the library ranked them.
pub struct Comparison<'a> {
    pub from: &'a ListedTrack,
    pub step: Option<IntensityStep>,
    pub to: Option<&'a ListedTrack>,
    pub ranking: Option<&'a Ranking>,
}

impl Comparison<'_> {
    /// Narrow a search's hits, in their order.
    pub fn within_search(&self, hits: &[ListedTrack]) -> Vec<ListedTrack> {
        hits.iter()
            .filter(|song| self.fits(song))
            .cloned()
            .collect()
    }

    /// Every song not in the set that fits, best fit first.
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
        let fit = |other: &ListedTrack| KeyFit::between(other.key, song.key);
        match self.to {
            Some(to) => fit(self.from).max(fit(to)),
            None => fit(self.from),
        }
    }

    /// The song's fit, once the library has ranked it.
    pub fn fit(&self, song: &ListedTrack) -> Option<u8> {
        self.ranking?.fit(song.track.id())
    }

    fn fits(&self, song: &ListedTrack) -> bool {
        let is_either = |other: &ListedTrack| song.track.id() == other.track.id();
        if is_either(self.from) || self.to.is_some_and(is_either) {
            return false;
        }
        if self.ranking.is_some() && self.fit(song).is_none() {
            return false;
        }
        let Some(step) = self.step else {
            return true;
        };
        match (overall(self.from), overall(song)) {
            (Some(from), Some(next)) => step.fits(from, next),
            _ => false,
        }
    }

    /// Best fit first; until the library has ranked them, best key and then
    /// closest to the intensity asked for.
    fn rank(&self, a: &ListedTrack, b: &ListedTrack) -> Ordering {
        if self.ranking.is_some() {
            return self.fit(b).cmp(&self.fit(a));
        }
        self.key_fit(a)
            .cmp(&self.key_fit(b))
            .then_with(|| self.distance(a).total_cmp(&self.distance(b)))
    }

    fn distance(&self, song: &ListedTrack) -> f32 {
        match (overall(self.from), overall(song)) {
            (Some(from), Some(next)) => {
                let wanted = self.step.map_or(from, |step| step.target(from));
                (next - wanted).abs()
            }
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
    use curria::features::{INTENSITY_PARTS, MusicalKey};
    use curria::sets::{Place, SetId};

    fn song(id: i64, intensity: f32, camelot: &str) -> ListedTrack {
        let mut song = listed(id, &[]);
        song.intensity = Some(IntensityCurve::new([intensity; INTENSITY_PARTS]));
        song.key = MusicalKey::read(camelot);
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
    fn ranked_songs_are_listed_best_fit_first_leaving_out_the_set() {
        let from = song(1, 30.0, "8A");
        let library = vec![
            from.clone(),
            song(2, 50.0, ""),
            song(3, 55.0, ""),
            song(4, 95.0, ""),
        ];
        let key = RankingKey {
            selected: TrackId(1),
            mode: NextMode::After,
            next: None,
        };
        let ranking = Ranking::new(
            key,
            &[
                RankedSong {
                    id: TrackId(4),
                    fit: 90,
                },
                RankedSong {
                    id: TrackId(2),
                    fit: 60,
                },
                RankedSong {
                    id: TrackId(3),
                    fit: 80,
                },
            ],
        );
        let comparison = Comparison {
            from: &from,
            step: None,
            to: None,
            ranking: Some(&ranking),
        };

        let listed = comparison.across_library(&library, &set_with(&[1, 3]));

        assert_eq!(ids(&listed), [4, 2]);
    }

    #[test]
    fn a_step_narrows_the_ranked_songs_keeping_their_order() {
        let from = song(1, 50.0, "8A");
        let library = vec![song(2, 30.0, ""), song(3, 70.0, ""), song(4, 25.0, "")];
        let key = RankingKey {
            selected: TrackId(1),
            mode: NextMode::After,
            next: None,
        };
        let ranking = Ranking::new(
            key,
            &[
                RankedSong {
                    id: TrackId(2),
                    fit: 40,
                },
                RankedSong {
                    id: TrackId(3),
                    fit: 90,
                },
                RankedSong {
                    id: TrackId(4),
                    fit: 70,
                },
            ],
        );
        let comparison = Comparison {
            from: &from,
            step: IntensityStep::new(-5),
            to: None,
            ranking: Some(&ranking),
        };

        let listed = comparison.across_library(&library, &set_with(&[1]));

        assert_eq!(ids(&listed), [4, 2]);
    }

    #[test]
    fn calmer_without_a_search_lists_calmer_songs_outside_the_set_best_key_first() {
        let from = song(1, 50.0, "8A");
        let library = vec![
            from.clone(),
            song(2, 30.0, "3B"),
            song(3, 34.0, "8A"),
            song(4, 26.0, "9A"),
            song(5, 60.0, "8A"),
            song(6, 35.0, "8A"),
        ];
        let comparison = Comparison {
            from: &from,
            step: IntensityStep::new(-5),
            to: None,
            ranking: None,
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
            step: IntensityStep::new(0),
            to: None,
            ranking: None,
        };

        assert_eq!(ids(&comparison.within_search(&hits)), [2, 4]);
    }

    #[test]
    fn more_intense_within_a_search_keeps_only_more_intense_hits() {
        let from = song(1, 50.0, "8A");
        let hits = vec![song(2, 54.0, ""), song(3, 70.0, "8A")];
        let comparison = Comparison {
            from: &from,
            step: IntensityStep::new(5),
            to: None,
            ranking: None,
        };

        assert_eq!(ids(&comparison.within_search(&hits)), [3]);
    }

    #[test]
    fn more_intense_without_a_search_lists_only_more_intense_songs() {
        let from = song(1, 50.0, "8A");
        let library = vec![song(2, 54.0, ""), song(3, 75.0, ""), song(4, 70.0, "")];
        let comparison = Comparison {
            from: &from,
            step: IntensityStep::new(5),
            to: None,
            ranking: None,
        };

        assert_eq!(
            ids(&comparison.across_library(&library, &set_with(&[1]))),
            [4, 3]
        );
    }

    #[test]
    fn unranked_songs_closest_to_the_step_come_first() {
        let from = song(1, 50.0, "");
        let library = vec![song(2, 65.0, ""), song(3, 72.0, "")];
        let comparison = Comparison {
            from: &from,
            step: IntensityStep::new(5),
            to: None,
            ranking: None,
        };

        assert_eq!(
            ids(&comparison.across_library(&library, &set_with(&[1]))),
            [3, 2]
        );
    }

    #[test]
    fn similar_without_a_search_puts_closest_first_when_keys_say_nothing() {
        let from = song(1, 50.0, "");
        let library = vec![song(2, 55.0, ""), song(3, 49.0, ""), song(4, 70.0, "")];
        let comparison = Comparison {
            from: &from,
            step: IntensityStep::new(0),
            to: None,
            ranking: None,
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
            step: IntensityStep::new(0),
            to: None,
            ranking: None,
        };

        assert!(comparison.within_search(&[unmeasured]).is_empty());
    }
}
