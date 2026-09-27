//! The catalog: what the user asserts about their library — the tracks, their
//! tags, and the labels assigned to them.

pub mod dedup;
pub mod find_duplicates;
pub mod import;
pub mod import_library;
pub mod labels;
pub mod list_tracks;
pub mod repository;
pub mod track;
pub mod training_labels;

pub use labels::{Label, LabelSource};
pub use repository::CatalogRepository;
pub use track::{AudioSource, Track, TrackId, TrackTags};
