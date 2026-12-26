use super::{NowPlaying, NowPlayingDisplay};
use crate::workers::Event;

/// Media controls are only offered on macOS.
pub struct SystemMedia;

impl SystemMedia {
    pub fn new(_: flume::Sender<Event>) -> Self {
        Self
    }
}

impl NowPlayingDisplay for SystemMedia {
    fn show(&mut self, _: Option<&NowPlaying>) {}
}
