# Tasks

Screenshots use a copy of the library.

## 1. Missing, not hidden

- [x] 1.1 Call songs the home no longer has missing in the code, where it calls them hidden, with no change in behaviour. Verify that the existing tests pass with only names changed

## 2. The library

- [x] 2.1 Add the migration for when a song was hidden, update `schema.sql`, and add hiding, showing again and listing hidden songs. Verify with the schema test and tests that a hidden song stays hidden after a sync, after returning from missing, and after a match with a hidden new copy
- [x] 2.2 Leave hidden songs out of search, next songs, suggestions for both kinds of tag, New songs, and tag lists and counts. Verify with one test for each
- [x] 2.3 Keep hidden songs in analysis, listening, training and recorded sound tag members. Verify with tests that training still uses a hidden song's answers and that hiding queues no genre write

## 3. Hiding in the app

- [x] 3.1 Mark hidden songs in the app's list of songs, and leave them out of the Library, its artist and album lists, tag pages, New songs, Confirm all guesses, and their counts. Verify with state tests for each
- [x] 3.2 Add Hide song and Show again to the song's menu, and the message with Undo. Verify with window tests that it acts on the song clicked, that Undo brings it back, and that a playing song plays on
- [x] 3.3 Show hidden songs in a set dimmed and marked. Verify with a state test that they play and are sent with the set, and screenshots at 960×600 and the default size

## 4. Hidden songs from Settings

- [x] 4.1 Add View hidden songs with their number to the Library section, and the screen it opens, with play, Show again, the words for none and the way back. Add a word for the screen to the screenshot example and to `CLAUDE.md`. Verify with window tests, and screenshots at 960×600 and the default size

## 5. Integration

- [x] 5.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
