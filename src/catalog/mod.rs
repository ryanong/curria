//! The catalog: what the user asserts about their library — the tracks, their
//! tags, and how well they fit each label.

pub mod dedup;
pub mod find_duplicates;
pub mod import;
pub mod import_library;
pub mod label_track;
pub mod labels;
pub mod list_tracks;
pub mod repository;
pub mod track;
pub mod training_labels;

pub use labels::{Example, Fit, Label, LabelExamples, Provenance};
pub use repository::CatalogRepository;
pub use track::{AudioSource, Track, TrackId, TrackTags};
