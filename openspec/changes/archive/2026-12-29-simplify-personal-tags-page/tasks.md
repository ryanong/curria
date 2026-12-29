# Tasks

Screenshots use a copy of the library.

## 1. A tag's page

- [x] 1.1 Show the Yes, Partly and No counts, the test results and the teaching playlist with Manage above the tabs. Verify with a window test for a tag with and without a playlist, and screenshots at 960×600 and the default size

## 2. The overview

- [x] 2.1 Give each standing a short reason beside its full sentence. Verify with tests for just started, not yet checked, still learning and reliable
- [x] 2.2 Replace the rows and the panel with the table, tags that are not reliable first. Verify with window tests that a line opens the tag and its button takes the next step, and screenshots at 960×600 and the default size with every column showing
- [x] 2.3 Fold ignored genres until opened. Verify with a window test that un-ignoring still works, and a screenshot

## 3. The sidebar

- [x] 3.1 Give a tag a right-click menu, also on ⇧F10, with Rename and Delete tag, which open its page at that step, and remove the panel's form of the tag actions. Verify with window tests that each acts on the tag clicked and that deleting waits for confirmation

## 4. Integration

- [x] 4.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
