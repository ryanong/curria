//! Sets: ordered sets of songs in sections, built beside the library.

pub mod edited_set;
pub mod next_song;
pub mod next_song_fit;
pub mod rank_next_songs;
pub mod set;
pub mod song_traits;

pub use edited_set::EditedSet;
pub use next_song::{Direction, KeyFit, SIMILAR_WITHIN};
pub use rank_next_songs::{NextMode, RankNextSongs, RankedSong};
pub use set::{Place, Section, Set, SetId};
pub mod repository;

pub use repository::{SetEntry, SetRepository, SongPlace};
