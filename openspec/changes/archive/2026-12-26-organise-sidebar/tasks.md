# Tasks

Screenshots use a copy of the library.

## 1. Folders in the library

- [x] 1.1 Add the migration for `set_folders` and each set's folder, and regenerate `schema.sql`. Verify with a migration test that existing sets keep their songs and have no folder
- [x] 1.2 Make, rename, list and expand folders, and give each `SetEntry` its folder. Verify with repository tests, including that saving a set keeps its folder
- [x] 1.3 Move sets and folders, refusing a folder into itself or one inside it. Verify with repository tests
- [x] 1.4 Delete a folder, moving its contents up. Verify with repository tests at two depths
- [x] 1.5 Make new sets in a given folder, and duplicates in the original's. Verify with library tests

## 2. Folders in the sidebar

- [x] 2.1 Work out the sidebar's contents from the folders, sets, tags and open folder in one function. Verify with unit tests of order, indent, an expanded folder and a folder on its own
- [x] 2.2 Draw folders, with an arrow that expands and a name that opens, and the title with a back arrow. Verify with state tests that the open screen does not change, and with screenshots expanded, on its own, empty and collapsed at 960×600 and 1280×860
- [x] 2.3 Make, rename and delete folders, and make new sets in the folder shown. Verify with state tests, including deleting the folder shown

## 3. Moving

- [x] 3.1 Drag sets and folders onto folders, the Sets heading and an open folder's title, marking where they would go. Verify with state tests, including a refused move, and by hand
- [x] 3.2 Give sets and folders a right-click menu with Move to folder, and let sidebar rows take focus so ⇧F10 opens it. Verify with a window test of the keys, and that ↑ and ↓ still move through song lists

## 4. Find a set or tag

- [x] 4.1 Match sets, folders, personal tags and saved sound tags by name, with the folders each is in. Verify with unit tests of case, accents, order and no match
- [x] 4.2 Draw the box and its results, and choose one. Verify with state tests for a set, a tag, a folder and Esc, and a screenshot of results
- [x] 4.3 Add ⌘K and its Edit menu item, the arrow keys and Return, and the collapsed icon. Verify with window tests of the keys

## 5. Integration

- [x] 5.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
