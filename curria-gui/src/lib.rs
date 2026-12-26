//! The curria desktop app: a gpui client over [`curria::Library`].
//!
//! Use cases never run on the UI thread. [`workers`] owns the libraries and
//! runs them on their own threads; the UI sends commands and renders the
//! events that come back.

pub mod keyboard;
pub mod look;
pub mod media;
pub mod playback;
pub mod state;
pub mod track_column;
pub mod ui;
pub mod workers;
