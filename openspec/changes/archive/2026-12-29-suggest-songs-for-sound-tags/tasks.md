# Tasks

Screenshots use a copy of the library.

## 1. The library

- [x] 1.1 List the 20 songs closest below a saved term's threshold, leaving out songs switched by hand, songs not listened to, and copies. Verify with tests for order, the limit, a switched song and two copies
- [x] 1.2 Clear a song's switch for a term, updating the members and the genre queue. Verify with a test that the song follows its likeness again

## 2. The tabs

- [x] 2.1 Show Songs and Suggestions with their numbers on a saved sound tag's page, Songs first, and leave near misses answered No out of Songs. Verify with state tests
- [x] 2.2 List the suggestions with their likeness, Yes and No, the note above them and the words for none, keeping their order while the tab is open. Verify with state tests, and screenshots at 960×600 and the default size; add a word for the tab to the screenshot example and to `CLAUDE.md`

## 3. Answering

- [x] 3.1 Answer a sound tag's suggestions in the list, and with 1 and 3. Verify with state tests, a window test that 2 does nothing and that keys do not act while typing, and that a personal tag's keys still work
- [x] 3.2 Skip with S and clear with Backspace, for both kinds of tag. Verify with state tests, including the last song and a song without an answer, and a window test that Backspace in the set panel still takes a song out of the set
- [x] 3.3 Undo the latest answer or clear with Z, step by step, for both kinds of tag. Verify with state tests for an answer by key, one by click, a changed answer, a cleared one, two steps, an answer that was not saved, and leaving the tab
- [x] 3.4 Show the keys and Undo above the songs, also for the closest songs, and the keys on the selected song's answer buttons, without Partly for a sound tag. Verify with window tests that press Undo, and screenshots of both kinds of tag at 960×600 and the default size

## 4. Integration

- [x] 4.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
