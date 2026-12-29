//! Recognising a missing song when it turns up again under a new identity.

mod carry_over_answers;
pub mod clean_missing_results;
pub mod match_songs;
pub mod pair_copies;
pub mod repository;
pub mod same_song;

pub use clean_missing_results::CleanMissingResults;
pub use match_songs::{MatchReport, MatchSongs, UnclearPair};
