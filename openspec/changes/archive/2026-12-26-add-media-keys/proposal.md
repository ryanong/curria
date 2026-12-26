# Proposal

## Why

Songs can only be controlled while curria's window has the keyboard. The user wants the Mac's media keys to play, pause and move between songs while they work in another app.

## What Changes

- The play/pause, next and previous media keys control curria, in the background and while typing. Headphone buttons and Control Center do the same.
- curria shows the loaded song in macOS's Now Playing: title, artist, length, position and whether it is playing.
- curria takes the media keys only once a song has been played, so until then they keep controlling other apps.
- Next and previous follow the list the song was played from, in the order it was shown, whatever screen is open. This also changes ⌘← and ⌘→, which today follow the open screen and ignore column sorting.

Not included: artwork in Now Playing, moving the position from Control Center, playing the next song by itself when one ends.

## Capabilities

### New Capabilities
- `media-keys`: control playback from macOS's media keys, headphones and Control Center, and show the loaded song there.

### Modified Capabilities
- `playback`: next and previous follow the list the song was played from.

## Impact

- `curria-gui`: `state/player.rs`, `state/shortcuts.rs`, `state/mod.rs`, every place that plays a song from a list, and a new macOS-only media module.
- New macOS-only dependency: `objc2-media-player` 0.3, in the `objc2` family already used.
- No schema or library change.
