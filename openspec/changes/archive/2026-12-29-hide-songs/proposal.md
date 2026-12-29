# Proposal

## Why

Some songs in the library are ones the user no longer wants to use, and they keep turning up in lists, searches and suggestions. The only way to be rid of one is to remove it from the DJ app or Music.

## What Changes

- A song's menu gains Hide song. A message names the song and offers Undo.
- A hidden song leaves Library, search, suggestions, artist and album lists, tag pages and New songs.
- It stays in the sets it is in, dimmed and marked hidden, and still plays and is sent with them.
- It keeps its tags, and they still teach curria.
- Settings gains View hidden songs, with their number, which lists them to play or show again.
- Updates do not bring a hidden song back, and hiding changes nothing in the DJ app, Music or the song's file.
- Specs that say "hidden" of a song missing from the home now say "missing".

Only the song chosen is hidden. Copies of it are not.

## Capabilities

### New Capabilities
- `hidden-songs`: hiding a song the user no longer wants to use, where that takes it out, what it keeps, and showing it again.

### Modified Capabilities
- `song-actions`: the song's menu has Hide song.
- `settings-screen`: the Library section opens the hidden songs.
- `sets`: hidden songs in a set are marked; a song missing from the home is called missing.
- `library-sync`: a song missing from the home is called missing, and stays hidden when it returns if the user hid it.

## Impact

- Library: a migration adds when a song was hidden to `tracks`; the listed songs, search, next songs, suggestions, New songs and sound tags leave hidden songs out of what they return.
- `curria-gui`: the song's menu, the set list, Settings and a new screen for hidden songs.
- Follows `suggest-songs-for-sound-tags`, whose suggestions also leave hidden songs out.
