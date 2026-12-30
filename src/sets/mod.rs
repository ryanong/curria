//! Sets: ordered sets of songs in sections, built beside the library.

pub mod edited_set;
pub mod folder_tree;
pub mod folders;
pub mod intensity_level;
pub mod next_song;
pub mod next_song_fit;
pub mod rank_next_songs;
pub mod repository;
pub mod set;
pub mod song_traits;

pub use edited_set::EditedSet;
pub use folder_tree::FolderTree;
pub use folders::{FolderId, SetFolder, SetFolders};
pub use intensity_level::IntensityLevel;
pub use next_song::{Direction, KeyFit, SIMILAR_WITHIN};
pub use rank_next_songs::{NextMode, RankNextSongs, RankedSong};
pub use repository::{SetEntry, SetRepository, SongPlace};
pub use set::{Place, Section, Set, SetId};
