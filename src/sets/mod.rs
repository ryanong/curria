//! Sets: ordered sets of songs in sections, built beside the library.

pub mod edited_set;
pub mod next_song;
pub mod set;

pub use edited_set::EditedSet;
pub use next_song::{Direction, KeyFit, SIMILAR_WITHIN};
pub use set::{Place, Section, Set, SetId};
pub mod repository;

pub use repository::{SetEntry, SetRepository, SongPlace};
