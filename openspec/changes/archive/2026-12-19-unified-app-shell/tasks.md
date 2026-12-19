# Tasks

## 0. Library

- [x] 0.1 Add `SoundTags::of_song` listing each saved sound tag with the song's likeness and whether the song has it, and verify unit tests for likeness order and a switched-off tag
- [x] 0.2 Add `SetRepository::places_of` listing the sets a song is in with its section and place, and verify a repository test
- [x] 0.3 Add `Library::song_details` (when added, where from, sound tags, sets) and a `SongDetails` query in the GUI's query worker, and verify a library test

## 1. Navigation

- [x] 1.1 Extend `state/navigation.rs` with set, personal tag and sound tag destinations and a collapsed flag, and verify unit tests for order, marking and returning to a kept area
- [x] 1.2 Replace `ui/nav_bar.rs` with a sidebar listing Library, New songs with its count, sets, personal tags, sound tags and Sources, collapsible to icons, and verify by running the app and collapsing it

## 2. Frame

- [x] 2.1 Make `ui/main_window.rs` draw sidebar, main, fluid right panel and player for every area, and verify each area opens inside it by running the app
- [x] 2.2 Add BPM and up to two tag pills to `ui/song_list.rs`, sortable by BPM, and verify a track row unit test for the two tags chosen and by running the app

## 3. Song details

- [x] 3.1 Build a song details view (facts, intensity, genre field, personal tags with Yes/Partly/No and search, sound tags with add/remove and search, sets) with a bottom slot, and verify state unit tests for the suggestion search ordering
- [x] 3.2 Use it in Library, personal tag, sound tag and New songs (confirm tiles and keyed sound pills in the slot), and verify the "same song, two areas" scenario by running the app
- [x] 3.3 Show key, BPM and the Yes/Partly/No question in `ui/player_bar.rs`, and verify the existing player answer tests still pass

## 4. Integration

- [x] 4.1 Update `add-sound-tags` task 5.2 to point to this change, run `cargo test -p curria-gui` and `openspec validate unified-app-shell --strict`, and verify both pass
