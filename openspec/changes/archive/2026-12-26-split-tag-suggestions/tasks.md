# Tasks

## 1. Songs tab

- [x] 1.1 List only Yes and Partly songs for a tag and verify with tests that suggestions and No answers are left out and playlist or genre songs are kept
- [x] 1.2 Count the same songs in the sidebar and verify with a test that a suggestion and a No do not count
- [x] 1.3 Add the open tab to the state, back to Songs when another tag is opened, and verify with tests
- [x] 1.4 Show the Songs and Suggestions tabs with their numbers, with Songs as a plain sortable table, and verify with the `tag` screenshot at 960×600 and the default size

## 2. Suggestions tab

- [x] 2.1 List unanswered suggestions least sure first, one row per song and none with an answered copy, and verify with tests
- [x] 2.2 Fix the list while the tab is open and verify with tests that an answered row keeps its place, a background update moves nothing, and reopening drops answered songs
- [x] 2.3 List the 20 closest songs when there are no suggestions, with its note and the empty message, and verify with tests, including a late reply for another tag
- [x] 2.4 Use the tab's list for the arrow keys and previous/next song and verify with tests
- [x] 2.5 Add a screenshot word for the Suggestions tab, document it in `CLAUDE.md`, and verify both sizes, with and without suggestions

## 3. Answer keys

- [x] 3.1 Answer with 1, 2 and 3, then select and play the next unanswered song from a third of the way in, and verify with tests for the middle and last song and for typing in a field
- [x] 3.2 Clear an answer with Z and change one by key or click, and verify with tests that the rating from before is restored

## 4. Song details

- [x] 4.1 Include tags answered No in the tag search, marked No, and verify with tests that they are listed only while typing and can be answered again

## 5. Remove Teach

- [x] 5.1 Open Suggestions from the "Answer songs" and "Listen to new finds" next steps, reword them, and verify with tests
- [x] 5.2 Remove the Teach mode button, the Teach screen, its side list, its run state and their tests, keeping the answer keys the new-tag screen uses, and verify that no Teach screen code is left and the new-tag tests pass

## 6. Integration

- [x] 6.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor` and verify both pass
- [x] 6.2 On a copy of `~/.curria/library.db`, verify that each tag's Songs number equals its Yes and Partly songs
