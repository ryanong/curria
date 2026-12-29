# Proposal

## Why

Clicking in a song list changes what the keys do next. After a click on a row, ← and → no longer jump in the song, and ↑ and ↓ move a highlight but not the selected song. Return then plays the song clicked, though another one is highlighted.

## What Changes

- ← and → jump in the playing song whatever was clicked last. Only typing in a field and an open menu keep them for themselves.
- ↑ and ↓ move the selection after a click, as they do before one, so Return plays the song highlighted.
- Return and Space already do the same after a click on a button in a row. Tests now keep it so.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `app-shortcuts`: the playback and song list keys do the same whatever was clicked last.

## Impact

- `curria-gui`: `ui/shortcuts.rs`, and the song tables (`ui/library_screen.rs`, `ui/tag_songs.rs`). No change to the library.
- Comes before `suggest-songs-for-sound-tags`, whose answer keys are used together with these.
