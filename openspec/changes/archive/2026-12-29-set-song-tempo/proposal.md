# Proposal

## Why

Some songs show the wrong tempo, often half or double, and some show none. There is no way to correct them in curria. A wrong tempo now matters more: `correct-intensity-level` makes a song's intensity follow it.

## What Changes

- Tempo in the song details can be set: choose it, then type a BPM or tap along to the song.
- A tempo the user set wins over the file's BPM and the measured one, and updates do not change it. "Use original" takes it back.
- Setting it changes at once everything that uses the song's tempo: the BPM shown and sorted by, its intensity, suggestions for sets, and searches by BPM.
- From the next update, it also helps choose half or double time for songs that sound like it.
- Copies of the song get the same tempo.
- Nothing is written to Music by setting it. A BPM waiting for approval takes the new value, and "Write measured BPMs to Music…" offers the user's tempo in place of the measured one.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `song-tempo`: a tempo set by the user comes first, and is used wherever a song's tempo is.
- `song-details`: the tempo can be typed or tapped.
- `semantic-search`: the BPM filter uses the user's tempo where there is one.
- `library-sync`: a BPM offered to the home is the user's where there is one.

## Impact

- Follows `correct-intensity-level`, which makes intensity depend on the shown tempo.
- `src/song_tempo/`, `src/browsing/list_tracks.rs`, `src/sets/song_traits.rs`, `src/search/`, and one migration.
- `curria-gui`: the song details panel and the query worker.
- Tag training and tag suggestions do not change: they only use what is measured from the audio.
