//! Recognising a hidden song when it turns up again under a new identity.

mod carry_over_answers;
pub mod clean_hidden_results;
pub mod match_songs;
pub mod pair_copies;
pub mod repository;
pub mod same_song;

pub use clean_hidden_results::CleanHiddenResults;
pub use match_songs::{MatchReport, MatchSongs, UnclearPair};
