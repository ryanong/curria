//! What the filters compare with: the songs that those listed must fit.

use curria::ListedTrack;
use curria::features::MusicalKey;
use curria::sets::KeyFit;

use super::super::row_key::shown_key;
use super::BpmRange;

/// The keys and tempos of the songs to fit: the set's selected song, and the
/// one after it when songs must go between the two. Each is `None` with no
/// song to fit, or when one of them lacks it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FittedTo {
    keys: Option<Vec<MusicalKey>>,
    tempos: Option<Vec<f64>>,
}

impl FittedTo {
    pub const NOTHING: Self = Self {
        keys: None,
        tempos: None,
    };

    pub fn songs(songs: &[&ListedTrack]) -> Self {
        if songs.is_empty() {
            return Self::default();
        }
        Self {
            keys: songs.iter().map(|song| shown_key(song)).collect(),
            tempos: songs.iter().map(|song| song.tempo.bpm()).collect(),
        }
    }

    pub fn has_key(&self) -> bool {
        self.keys.is_some()
    }

    /// Whether `key` is the same as, or blends with, the key of every song.
    pub fn blends(&self, key: Option<MusicalKey>) -> bool {
        self.keys.as_ref().is_some_and(|keys| {
            keys.iter()
                .all(|fitted| KeyFit::between(Some(*fitted), key) != KeyFit::Apart)
        })
    }

    /// The tempos close to each song.
    pub fn close_tempos(&self) -> Option<Vec<BpmRange>> {
        let tempos = self.tempos.as_ref()?;
        Some(tempos.iter().map(|bpm| BpmRange::close_to(*bpm)).collect())
    }
}
