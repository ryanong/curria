//! The catalog: what the user asserts about their library — the tracks, their
//! tags, and how well they fit each label.

pub mod approve_changes;
pub mod choose_home;
pub mod dedup;
pub mod delete_tag;
pub mod find_duplicates;
pub mod genre_labels;
pub mod genre_rewrite;
pub mod genre_tokens;
pub mod genre_write_queue;
pub mod home;
pub mod home_genre_changes;
pub mod ignored_genres;
pub mod import_review;
pub mod label_track;
pub mod labels;
pub mod list_home_playlists;
pub mod list_tracks;
pub mod mark_training_playlist;
pub mod playlist_guess;
pub mod playlist_reviews;
pub mod playlists_from_folders;
pub mod rename_tag;
pub mod repository;
pub mod rewrite_genres;
pub mod sync_library;
pub mod tag_names;
pub mod track;
pub mod track_metadata;
pub mod training_playlists;
pub mod unmark_training_playlist;
pub mod unreadable_song;
pub mod waiting_changes;
pub mod watched_folders;
pub mod write_to_home;

pub use labels::{Example, Fit, Label, LabelExamples, Provenance};
pub use repository::CatalogRepository;
pub use track::{AudioSource, Track, TrackId, TrackTags};
pub use track_metadata::TrackMetadata;
