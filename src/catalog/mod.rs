//! The catalog: what the user asserts about their library — the tracks, their
//! tags, and the labels assigned to them.

pub mod dedup;
pub mod import;
pub mod track;

pub use track::{AudioSource, Track, TrackId, TrackTags};
