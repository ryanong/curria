//! macOS's MediaPlayer framework. Everything here runs on the main thread.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSDictionary, NSNumber, NSString};
use objc2_media_player::{
    MPMediaItemPropertyArtist, MPMediaItemPropertyPlaybackDuration, MPMediaItemPropertyTitle,
    MPNowPlayingInfoCenter, MPNowPlayingInfoPropertyElapsedPlaybackTime,
    MPNowPlayingInfoPropertyPlaybackRate, MPNowPlayingPlaybackState, MPRemoteCommand,
    MPRemoteCommandCenter, MPRemoteCommandEvent, MPRemoteCommandHandlerStatus,
};

use super::{MediaCommand, NowPlaying, NowPlayingDisplay};
use crate::workers::Event;

type Entry = (&'static NSString, Retained<AnyObject>);

/// Shows the loaded song in Now Playing and sends the media commands as
/// events.
pub struct SystemMedia {
    events: flume::Sender<Event>,
    takes_commands: bool,
}

impl SystemMedia {
    pub fn new(events: flume::Sender<Event>) -> Self {
        Self {
            events,
            takes_commands: false,
        }
    }

    /// Only once a song is shown: taking the commands takes the media keys
    /// from other apps.
    fn take_commands_once(&mut self) {
        if self.takes_commands {
            return;
        }
        self.takes_commands = true;
        // SAFETY: called on the main thread, with the framework's own objects.
        unsafe {
            let center = MPRemoteCommandCenter::sharedCommandCenter();
            self.answer(&center.playCommand(), MediaCommand::Play);
            self.answer(&center.pauseCommand(), MediaCommand::Pause);
            self.answer(&center.stopCommand(), MediaCommand::Pause);
            self.answer(&center.togglePlayPauseCommand(), MediaCommand::PlayOrPause);
            self.answer(&center.nextTrackCommand(), MediaCommand::Next);
            self.answer(&center.previousTrackCommand(), MediaCommand::Previous);
            disable_the_rest(&center);
        }
    }

    fn answer(&self, remote: &MPRemoteCommand, command: MediaCommand) {
        let events = self.events.clone();
        let handler = RcBlock::new(move |_: NonNull<MPRemoteCommandEvent>| {
            match events.send(Event::Media(command)) {
                Ok(()) => MPRemoteCommandHandlerStatus::Success,
                Err(_) => MPRemoteCommandHandlerStatus::CommandFailed,
            }
        });
        // SAFETY: the command copies the handler and keeps it.
        unsafe {
            remote.setEnabled(true);
            remote.addTargetWithHandler(&handler);
        }
    }
}

impl NowPlayingDisplay for SystemMedia {
    fn show(&mut self, song: Option<&NowPlaying>) {
        if song.is_some() {
            self.take_commands_once();
        }
        let info = song.map(info_of);
        // SAFETY: each key holds the type the framework documents for it.
        unsafe {
            let center = MPNowPlayingInfoCenter::defaultCenter();
            center.setNowPlayingInfo(info.as_deref());
            center.setPlaybackState(playback_state(song));
        }
    }
}

/// # Safety
///
/// Call it on the main thread.
unsafe fn disable_the_rest(center: &MPRemoteCommandCenter) {
    unsafe {
        center.changePlaybackPositionCommand().setEnabled(false);
        center.changePlaybackRateCommand().setEnabled(false);
        center.changeRepeatModeCommand().setEnabled(false);
        center.changeShuffleModeCommand().setEnabled(false);
        center.skipForwardCommand().setEnabled(false);
        center.skipBackwardCommand().setEnabled(false);
        center.seekForwardCommand().setEnabled(false);
        center.seekBackwardCommand().setEnabled(false);
        center.ratingCommand().setEnabled(false);
        center.likeCommand().setEnabled(false);
        center.dislikeCommand().setEnabled(false);
        center.bookmarkCommand().setEnabled(false);
        center.enableLanguageOptionCommand().setEnabled(false);
        center.disableLanguageOptionCommand().setEnabled(false);
    }
}

fn playback_state(song: Option<&NowPlaying>) -> MPNowPlayingPlaybackState {
    match song {
        Some(song) if song.playing => MPNowPlayingPlaybackState::Playing,
        Some(_) => MPNowPlayingPlaybackState::Paused,
        None => MPNowPlayingPlaybackState::Stopped,
    }
}

fn info_of(song: &NowPlaying) -> Retained<NSDictionary<NSString, AnyObject>> {
    let rate = if song.playing { 1.0 } else { 0.0 };
    // SAFETY: the keys are constants of the framework.
    let (always, artist, duration) = unsafe {
        (
            [
                (MPMediaItemPropertyTitle, text(&song.title)),
                (
                    MPNowPlayingInfoPropertyElapsedPlaybackTime,
                    number(song.position_secs),
                ),
                (MPNowPlayingInfoPropertyPlaybackRate, number(rate)),
            ],
            song.artist
                .as_deref()
                .map(|artist| (MPMediaItemPropertyArtist, text(artist))),
            song.duration_secs
                .map(|secs| (MPMediaItemPropertyPlaybackDuration, number(secs))),
        )
    };
    let entries: Vec<Entry> = always.into_iter().chain(artist).chain(duration).collect();
    let (keys, values): (Vec<_>, Vec<_>) = entries.into_iter().unzip();
    NSDictionary::from_retained_objects(&keys, &values)
}

fn text(words: &str) -> Retained<AnyObject> {
    NSString::from_str(words).into()
}

fn number(value: f64) -> Retained<AnyObject> {
    NSNumber::new_f64(value).into()
}
