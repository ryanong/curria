# Design

## Context

- `Sidebar` draws flat lists of `Entry`, each opening an `Area`. `sidebar_order` gives the same order to the keyboard and tests.
- Sets are stored in `sets`, listed oldest first. Saving a set replaces its sections and songs, and updates only its name in `sets`.
- The sidebar's collapsed choice is a file beside the library.
- `state/names.rs` already matches set names for the Library's search.

## Goals / Non-Goals

**Goals:**
- Folders that belong to the library, so a backup holds them.
- The sidebar's contents as a pure function of folders, sets, tags, the open folder and the typed words, tested without a window.

**Non-Goals:**
- Folders for personal or sound tags. Nothing here prevents them later.
- Showing or matching the DJ app's playlist folders. Sending a set still makes a playlist outside any folder.
- Ordering sets or folders by hand.
- Changing the Library's search, which still lists matching sets.

## Decisions

### Folders are rows with a parent
A `set_folders` table holds `id`, `name`, `parent_id` (null at the top) and `is_expanded`. `sets` gains a nullable `folder_id`. A `SetFolders` repository makes, renames, moves and deletes folders, and refuses to move a folder into itself or anything inside it.

- Alternative: a path string on each set, such as "Gigs/2026". Renaming would rewrite many rows, and an empty folder could not exist.

### Deleting moves the contents up
Deletion moves the folder's sets and folders to its parent, then deletes the row, in one transaction. No set is lost, so it needs no confirmation.

### Expanded is stored with the folder
It is a choice about that folder and should go when the folder goes. The folder opened on its own is not stored: the app starts on the whole sidebar.

### The sidebar has three contents
`SidebarView` is one of: everything, one folder, or results. Typing shows results, and clearing goes back to whichever came before. The open folder is kept apart from `Area`, because opening a folder must not change the screen.

- Alternative: `Area::Folder`. It would replace the open screen, which is what the user did not want.

### Order within a folder
Folders come first, by name, then sets oldest first as today.

### Moving without the mouse
A set's or folder's right-click menu has "Move to folder", listing every folder by its path and "No folder". Sidebar rows take keyboard focus, so ⇧F10 opens the menu there. The component library supplies the menu and the key.

### Finding by name
The find box uses the matching in `state/names.rs`, over sets, folders and tags already in memory, so results come as the user types with no query.

## Risks / Trade-offs

- [A stored loop of folders would hang the sidebar] → moves are checked in the repository, and drawing stops at a folder already drawn.
- [Click on the arrow and click on the name differ by a few points] → the arrow gets its own 24-point target.
- [Library and Sources are out of sight inside a folder] → back is always at the top, and the area keys still work.
- [Focusable rows could take ↑ and ↓ from song lists] → a focused sidebar has its own key context, as the set panel has.

## Migration Plan

One migration adds the table and the column. Existing sets have no folder, so the sidebar looks the same until a folder is made.
