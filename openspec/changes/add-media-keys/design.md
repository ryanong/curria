# Design

## Context

- `LibraryState` already has `play_or_pause_anything`, `play_next_song` and `play_previous_song` (`state/shortcuts.rs`). They run from window actions, so only when the window has the keyboard.
- `listed_beside_loaded` looks in `songs_in_open_area()`. That is empty of the loaded song on other screens, is the suggestions beside a set, and is unsorted: sorting lives in `SongList::order`.
- Workers report through one `flume` channel that `forward_events` applies on the UI thread, whether or not the window is in front.
- `cargo run` starts the app from "Curria Dev.app" (`scripts/run_macos.sh`), so development and release builds both have a bundle ID.

## Goals / Non-Goals

**Goals:**
- One path for next and previous, whatever asked for it.
- Media code that is thin and macOS-only, with its decisions testable without macOS.

**Non-Goals:**
- Artwork, scrubbing from Control Center, playing on by itself.
- Media keys on other systems.

## Decisions

### Use MediaPlayer through `objc2-media-player`
`MPRemoteCommandCenter` receives the commands and `MPNowPlayingInfoCenter` shows the song. No permission is needed, and headphones and Control Center come with it.

- Alternative: `souvlaki`. Cross-platform, but another wrapper over the same two classes, and the app is macOS-only.
- Alternative: an event tap on the media keys. Needs Accessibility permission and takes the keys from other apps.

### Commands arrive as events
Handlers send `Event::Media(MediaCommand)` on the existing channel and return success. `MediaCommand` is `Play`, `Pause`, `PlayOrPause`, `Next` or `Previous`; a stop command sends `Pause`. `LibraryState` answers with the methods the shortcuts use. `Play` does nothing while playing and `Pause` nothing while paused. Commands not offered, such as changing the position, are disabled.

### Register on the first song
Handlers are added when the first song starts, not at launch. Registering at launch could take the keys from Music.

### Publish from state, only on change
A `NowPlaying` value (title, artist, length, position, playing) is derived from `Player` and the song's row. A small publisher compares it with the last one sent and publishes when the song, playing or length changes, or when the position is more than a second from where it should be by now. macOS moves the position itself from the rate, so the ten position events a second are not passed on. `playbackState` is set explicitly, because macOS does not work it out from the audio.

### The list played from is a snapshot of song IDs
`Player` holds `played_from: Vec<TrackId>`. Playing from a list passes the IDs in the order shown; `SongList` passes its sorted order, and the set panel its set's songs. Next and previous walk this list and skip songs that have gone.

- Alternative: remember the area and work the list out again. It would follow later edits, but searching or sorting would change what is next without the user asking, and sorting is not in the state.
- Trade-off: songs added to a set after playing started are not followed until a song is played from it again.

## Risks / Trade-offs

- [macOS may not send the keys to the app as expected] → task 1.1 proves it first, in the dev bundle, before the rest is built.
- [Another app that starts playing takes the keys] → standard macOS behaviour; playing in curria takes them back.
- [A place that plays a song forgets to say which list] → `play` takes the list as an argument, so the compiler finds every caller.
