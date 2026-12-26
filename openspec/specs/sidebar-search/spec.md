# sidebar-search Specification

## Purpose

Let the user reach any set, folder or tag by typing part of its name in the sidebar, without opening folders to look for it.

## Requirements

### Requirement: Find a set or tag by name
The sidebar MUST have a box that finds sets, set folders, personal tags and saved sound tags by name as the user types, ignoring case and accents. It MUST NOT list songs. Results MUST replace the lists below it, grouped as Sets, Personal tags and Sound tags, best match first. A set or folder inside a folder MUST show the folders it is in.

#### Scenario: Sets and tags
- **WHEN** the user types "fl" and has the set Floor work in "Gigs / 2026", the tag FLOWING and the saved sound tag flute
- **THEN** Floor work is listed under Sets with "Gigs / 2026", FLOWING under Personal tags and flute under Sound tags

#### Scenario: From inside a folder
- **WHEN** the sidebar shows Practice on its own and the user types "friday"
- **THEN** Friday is found, though it is in Gigs

#### Scenario: Nothing found
- **WHEN** nothing matches
- **THEN** the sidebar says so

### Requirement: Choose a result
Choosing a set or tag MUST open it and keep the results. Choosing a folder MUST show it on its own and clear the box.

#### Scenario: A set
- **WHEN** the user chooses Friday among the results
- **THEN** Friday opens, is marked as open, and the results stay

#### Scenario: A folder
- **WHEN** the user chooses Gigs among the results
- **THEN** the box is empty and the sidebar shows what is in Gigs

### Requirement: Leave the results
Clearing the box, or pressing Esc in it, MUST bring back what the sidebar showed before, with the same folders expanded. It MUST NOT clear the selected song.

#### Scenario: Escape
- **WHEN** the sidebar showed Gigs, the user typed "fl" and presses Esc
- **THEN** the box is empty and the sidebar shows Gigs

### Requirement: Find from the keyboard
In the box, ↓ and ↑ MUST move through the results and Return MUST choose one, the first when none is marked.

#### Scenario: Second result
- **WHEN** the user types "fri", presses ↓ twice and then Return
- **THEN** the second result opens

### Requirement: Find from a collapsed sidebar
A collapsed sidebar MUST show a search icon in place of the box. Choosing it, or pressing ⌘K, MUST expand the sidebar and put the cursor in the box.

#### Scenario: Collapsed
- **WHEN** the sidebar is collapsed and the user presses ⌘K
- **THEN** the sidebar expands and typing goes to the box
