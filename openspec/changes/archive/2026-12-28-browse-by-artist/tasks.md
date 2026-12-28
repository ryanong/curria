# Tasks

Build after `add-songs-anywhere`, which adds the song's menu. Screenshots use a copy of the library.

## 1. Narrow the Library

- [x] 1.1 Narrow the track list to an artist or album before the filters. Verify with unit tests of case, a missing album artist and two albums of one title
- [x] 1.2 Keep search results, name matches and the next song within it. Verify with state tests, including that no set is listed
- [x] 1.3 Show the chip and clear it, keeping the selection. Verify with state tests, including visiting another area, and a screenshot

## 2. What the library says

- [x] 2.1 Work out the songs, sets and tags for the line, counting copies once. Verify with unit tests, including no sets and no tags
- [x] 2.2 Keep it in step with set and tag changes. Verify with state tests for the open set and one that is not open
- [x] 2.3 Draw the line, with sets and tags that open. Verify with screenshots at 960×600 and 1280×860, for an artist in several sets and one in none

## 3. The menu

- [x] 3.1 Add Go to artist and Go to album, disabled when the song does not say. Verify with state tests from the Library, a tag and a set

## 4. Integration

- [x] 4.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
