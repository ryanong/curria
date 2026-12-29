# Tasks

## 1. The BPM shown

- [x] 1.1 Show a measured BPM without the ~ and drop `ShownTempo::measured`. Verify with the `shown_tempo` tests, and a screenshot of a copy of the library with a measured song in the list and in song details
- [x] 1.2 Reword the song-tempo purpose in `openspec/specs/song-tempo/spec.md`, which says a measured tempo is marked. Verify that no spec still says so

## 2. Integration

- [x] 2.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
