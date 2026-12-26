//! Recognising a hidden song when it turns up again under a new identity.

pub mod clean_hidden_results;
pub mod match_songs;
pub mod pair_copies;
pub mod repository;
pub mod same_song;

pub use match_songs::{MatchReport, MatchSongs, UnclearPair};
pub use clean_hidden_results::CleanHiddenResults;
