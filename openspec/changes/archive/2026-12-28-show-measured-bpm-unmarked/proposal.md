# Proposal

## Why

A BPM curria measured is shown with a ~ before it, such as ~84. The mark clutters the lists and the user does not want it.

## What Changes

- A measured BPM is shown as a plain number, like one from the song's file, everywhere a BPM is shown.

Which BPM is shown does not change: the file's own first, then a measured one that is sure or an estimate. Nothing changes about writing BPMs to the home.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `song-tempo`: a measured BPM is no longer marked.

## Impact

- Library: `src/song_tempo/shown_tempo.rs`.
- `curria-gui`: `state/track_row.rs`, and tests that expect the mark.
