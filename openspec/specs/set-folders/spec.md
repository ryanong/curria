# set-folders Specification

## Purpose

Let the user keep sets in folders within folders, and browse them in the sidebar either in place or one folder at a time.

## Requirements

### Requirement: Keep sets in folders
The user MUST be able to make, name and rename folders, and put sets and other folders in them, to any depth. A set or folder MUST be in at most one folder. Folders MUST be kept in the library and included in its backups. Within a folder, folders MUST come first by name, then sets oldest first.

#### Scenario: Folder in a folder
- **WHEN** the user makes the folder 2026 inside Gigs and puts Friday in it
- **THEN** Friday is in 2026, 2026 is in Gigs, and both are so after reopening the app

#### Scenario: Before any folder
- **WHEN** a library from before folders is opened
- **THEN** every set is listed outside any folder, in the order it had

### Requirement: Expand a folder in place
Choosing a folder's arrow MUST show or hide its contents under it, indented, without changing anything else in the sidebar. Which folders are expanded MUST be kept when the app is reopened.

#### Scenario: Expand
- **WHEN** the user chooses the arrow beside Gigs
- **THEN** its folders and sets appear under it, and the rest of the sidebar stays

#### Scenario: Reopen the app
- **WHEN** Gigs is expanded and the app is reopened
- **THEN** Gigs is still expanded

### Requirement: Open a folder on its own
Choosing a folder's name MUST make the sidebar show only that folder's contents below the find box, under the folder's name and a back arrow. Back MUST go up one folder, and from an outermost folder to the whole sidebar. Opening a folder or going back MUST NOT change the open screen. The app MUST start on the whole sidebar.

#### Scenario: Open
- **WHEN** the set My journey is open and the user chooses the name Gigs
- **THEN** the sidebar shows only what is in Gigs, titled Gigs, and My journey is still open beside it

#### Scenario: Back from a folder in a folder
- **WHEN** the user opens Gigs, then 2026, then chooses back twice
- **THEN** the sidebar shows Gigs, then the whole sidebar

#### Scenario: Empty folder
- **WHEN** the user opens a folder with nothing in it
- **THEN** the sidebar says it is empty and offers a new set

### Requirement: New sets go where the user is
A new set or folder MUST be made in the folder the sidebar is showing on its own, or outside any folder when it shows none. A duplicate MUST be made in the original's folder.

#### Scenario: New set inside a folder
- **WHEN** the sidebar shows Gigs on its own and the user presses ⌘N
- **THEN** the new set opens and is in Gigs

#### Scenario: Duplicate
- **WHEN** the user duplicates Friday, which is in Gigs
- **THEN** "Friday copy" is in Gigs

### Requirement: Move sets and folders
The user MUST be able to move a set or folder by dragging it onto a folder, or onto the Sets heading to take it out of every folder. With a folder open on its own, dropping on its title MUST move the item up one folder. The place it would go to MUST be marked while dragging. The same moves MUST be possible from the keyboard. A folder MUST NOT move into itself or a folder inside it.

#### Scenario: Drag into a folder
- **WHEN** the user drags My journey onto Gigs
- **THEN** My journey is in Gigs, with its songs unchanged

#### Scenario: From the menu
- **WHEN** the user opens a set's menu with ⇧F10 and chooses Move to folder, then "Gigs / 2026"
- **THEN** the set is in 2026

#### Scenario: Into itself
- **WHEN** the user drags Gigs onto 2026, which is inside Gigs
- **THEN** 2026 is not marked as a place to drop, and nothing moves

### Requirement: Delete a folder without losing sets
Deleting a folder MUST move the sets and folders in it to the folder it was in, or outside any folder. It MUST NOT delete a set.

#### Scenario: Delete
- **WHEN** the user deletes 2026, which is in Gigs and holds Friday
- **THEN** Friday is in Gigs with its songs unchanged

#### Scenario: Delete the folder being shown
- **WHEN** the sidebar shows 2026 on its own and the user deletes it
- **THEN** the sidebar shows Gigs
