# Tasks

Build after `organise-sidebar`. Screenshots use a copy of the library.

## 1. Try the side menu

- [x] 1.1 Put a search box in a side menu and check that typing, ↑, ↓, Return, Esc and moving the pointer into it work, with a window test. Record in `design.md` whether the library's side menu is used or the app draws its own

## 2. Adding in the library

- [x] 2.1 Add the migration for when sets were changed and sound tags switched, and regenerate `schema.sql`. Verify with a migration test, and a test that saving a set moves its date
- [x] 2.2 Add a song to the end of a stored set and take it out again. Verify with library tests, including a set that has it
- [x] 2.3 Put a sound tag's switch back as it was, or remove it. Verify with library tests that the song follows its likeness again
- [x] 2.4 List the personal tags, sound tags and sets used latest. Verify with library tests, including that playlist and genre ratings do not count

## 3. Adding and undoing in the app

- [x] 3.1 Add a song to a target, through the open set's edits when it is open. Verify with state tests for each target, a song already there, and the open set's own undo
- [x] 3.2 Give messages an Undo that puts things back or says they have changed since. Verify with state tests for each target, and a screenshot of the message

## 4. Dropping on the sidebar

- [x] 4.1 Take songs on sets, personal tags and sound tags, results included, marking the one pointed at. Verify with state tests and by hand
- [x] 4.2 Expand a folder held over, scroll near the edges, and show names while collapsed. Verify with a state test of the folder and by hand

## 5. The menu

- [x] 5.1 Open a menu on songs in the Library, name matches, tag screens, sets and suggestions, by right-click and ⇧F10. Verify with a window test that the selection stays, and that New songs has none
- [x] 5.2 Add the three side menus with their search, latest 10 and marks. Verify with state tests of what each lists, and a screenshot at 960×600

## 6. Copy and paste

- [x] 6.1 Copy a song with ⌘C, the menu and the Edit menu, and paste it into a set or tag. Verify with state tests for each screen, and window tests that text fields keep both keys and that foreign text adds nothing

## 7. Integration

- [x] 7.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
