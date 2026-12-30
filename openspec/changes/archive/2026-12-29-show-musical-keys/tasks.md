# Tasks

Screenshots use a copy of the library.

## 1. The library

- [x] 1.1 Add a key that reads Camelot codes and musical keys, writes both with one spelling each, and orders round the wheel; use it for the Camelot code. Verify with tests for all 24 keys, other spellings such as G#m and Db, words that are not a key, and the order
- [x] 1.2 Read the chosen notation from the config file, Camelot when absent. Verify with config tests

## 2. Showing and sorting

- [x] 2.1 Hold the key in a song's row, from the measured key or else the file's, and sort by it round the wheel, in lists and in a set's sections. Verify with tests for 10A after 2A, a file's Cm, no key and an unreadable key
- [x] 2.2 Show the key as chosen in song details, the player bar and search reasons, keeping "same key" and "blends". Verify with state tests for each notation
- [x] 2.3 Show the key as chosen in every song list, stacked for Both, with blending keys marked on both lines. Verify with a state test that marks are the same under each notation, and screenshots of a set, New songs, the Library, a tag and a search at 960×600 and the default size

## 3. Settings

- [x] 3.1 Add the Song keys section after Sound, saving the choice and applying it at once. Verify with state tests that it is kept after reopening and leaves the file's other values, and screenshots of Settings at 960×600 and the default size

## 4. Integration

- [x] 4.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
