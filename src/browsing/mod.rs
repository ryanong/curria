//! What a client shows of the library: its songs together with what the other
//! contexts know about them. Nothing here is stored.

pub mod list_tracks;
pub mod song_details;

pub use list_tracks::{ListTracks, ListedTrack, TrackOrder};
pub use song_details::SongDetails;
