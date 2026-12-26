//! The system's media controls: the media keys, headphone buttons and
//! Control Center, and the song they show.

#[cfg(target_os = "macos")]
mod mac_media;
#[cfg(not(target_os = "macos"))]
mod no_media;
mod now_playing;

#[cfg(target_os = "macos")]
pub use mac_media::SystemMedia;
#[cfg(not(target_os = "macos"))]
pub use no_media::SystemMedia;
pub use now_playing::{NowPlaying, NowPlayingDisplay, NowPlayingPublisher};

/// What a media key, headphone button or Control Center asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    Play,
    Pause,
    PlayOrPause,
    Next,
    Previous,
}
