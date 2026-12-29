# song-actions Specification

## Purpose

Let the user put a song in any set or tag from wherever the song is listed, by dropping, from a menu or by pasting, without leaving the screen they are on.

## Requirements

### Requirement: Adding a song
Adding a song to a set MUST put it at the end of the set's last section, unless the user chose a place. Adding it to a personal tag MUST answer Yes, also when the answer was Partly or No. Adding it to a sound tag MUST switch that sound tag on. The open screen and its selection MUST stay as they were, except where a paste says otherwise.

#### Scenario: A set that is not open
- **WHEN** Library is open and the user adds Love Song to Friday
- **THEN** Love Song is the last song of Friday, and Library is still open

#### Scenario: Answered No before
- **WHEN** Love Song was answered No for FLOWING and the user adds it to FLOWING
- **THEN** Love Song is FLOWING

#### Scenario: Already there
- **WHEN** the user adds a song to a set or tag that fully has it
- **THEN** nothing changes, and the app says it is already there

### Requirement: Drop on the sidebar
The user MUST be able to drop a song on a set, personal tag or saved sound tag in the sidebar, including among the find box's results. The one it would go to MUST be marked while dragging. Holding a song over a closed folder MUST expand it. Near the top or bottom of the lists, the sidebar MUST scroll. With the sidebar collapsed, the name of the one pointed at MUST be shown.

#### Scenario: Drop on a tag
- **WHEN** the user drags Love Song from Library onto FLOWING
- **THEN** FLOWING is marked while pointed at, and after the drop Love Song is FLOWING

#### Scenario: A set in a closed folder
- **WHEN** the user holds a song over the closed folder Gigs
- **THEN** Gigs expands, and the song can be dropped on Friday inside it

#### Scenario: Not a place for songs
- **WHEN** the user drops a song on Library, a folder or a heading
- **THEN** nothing is marked and nothing changes

#### Scenario: From one set to another
- **WHEN** the user drags a song from the open set onto Friday
- **THEN** the song is in both sets

### Requirement: A song's menu
Right-clicking a song in the Library, on a tag's screen, in a set or beside one MUST open a menu for that song with Copy, Add personal tag, Add sound tag, Add to set and, last, Hide song, or Show again when it is hidden. ⇧F10 MUST open it for the selected song, and the whole menu MUST work from the keyboard. Opening it MUST NOT change the selection.

#### Scenario: Right-click
- **WHEN** Ke Ahi is selected and the user right-clicks Love Song
- **THEN** the menu acts on Love Song, and Ke Ahi stays selected

#### Scenario: Without the mouse
- **WHEN** the user presses ⇧F10 with Love Song selected, chooses Add to set, types "fri" and presses Return
- **THEN** Love Song is added to Friday

#### Scenario: A hidden song in a set
- **WHEN** the user right-clicks a hidden song in a set and chooses Show again
- **THEN** the song is no longer hidden or marked so

### Requirement: Search in the Add menus
Each Add item MUST open a side menu with a search box over the user's personal tags, saved sound tags or sets. Typing MUST list those whose name matches, best first. With the box empty it MUST list the 10 changed or used latest, latest first. A set in a folder MUST show its folder. Those the song already has MUST be marked, with Partly and No shown as such for personal tags.

#### Scenario: Latest sets
- **WHEN** the user has 14 sets and opens Add to set
- **THEN** the 10 sets changed latest are listed, latest first

#### Scenario: Search
- **WHEN** the user types "sun" and Sunday Wave is not among the latest 10
- **THEN** Sunday Wave is listed

#### Scenario: Already in a set
- **WHEN** Love Song is in Friday and the user opens its Add to set
- **THEN** Friday is marked as having it, and choosing it changes nothing

#### Scenario: None yet
- **WHEN** the user has no personal tags and opens Add personal tag
- **THEN** the side menu says there are none yet

### Requirement: Copy and paste a song
⌘C and the menu's Copy MUST copy a song. ⌘V MUST add it to the open set after its selected song, or at the end when none is selected, and select it, or add it to the open personal or sound tag. Pasting where songs cannot be added MUST do nothing. Pasted in another app, it MUST be "Artist – Title". In a text field these keys MUST act on text.

#### Scenario: Into a set
- **WHEN** the user copies Love Song in Library, opens Friday, selects its second song and presses ⌘V
- **THEN** Love Song is Friday's third song and is selected

#### Scenario: Already in the set
- **WHEN** the user pastes a song the open set has
- **THEN** no song moves, and the app says it is already there

#### Scenario: Into a tag
- **WHEN** the user presses ⌘V on the FLOWING screen with Love Song copied
- **THEN** Love Song is FLOWING

#### Scenario: Something else copied since
- **WHEN** the user copies a song, then copies text in another app, and presses ⌘V in a set
- **THEN** the set is unchanged

### Requirement: Undo an add
After a song is added by dropping, from its menu or by pasting, a message MUST name the song and where it went, with Undo. Undo MUST put the set or tag back as it was for that song, including an earlier answer and the song's genre. When the song has changed there since, Undo MUST change nothing and say so.

#### Scenario: Undo a tag
- **WHEN** Love Song was partly FLOWING, the user drops it on FLOWING and presses Undo
- **THEN** Love Song is partly FLOWING again

#### Scenario: Undo a sound tag
- **WHEN** the user adds "piano" to a song below its threshold and presses Undo
- **THEN** the song does not have "piano", and follows its likeness again

#### Scenario: Moved since
- **WHEN** the user adds a song to Friday, opens Friday, takes it out and then presses Undo
- **THEN** Friday is unchanged, and the app says the song has changed there since
