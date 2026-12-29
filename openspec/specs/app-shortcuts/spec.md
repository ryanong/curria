# app-shortcuts Specification

## Purpose

The menu bar and the keyboard shortcuts that work anywhere in the desktop app, following macOS conventions, and how they coexist with screen-specific keys and typing.

## Requirements

### Requirement: The app has a macOS menu bar

The app MUST show a menu bar with Curria, File, Edit, View, Playback and Window menus. Every app-wide shortcut MUST appear on its menu item. A menu item MUST be disabled when its action cannot run.

#### Scenario: Shortcut is discoverable
- **WHEN** the user opens the Playback menu
- **THEN** it lists Play/Pause with Space, the 10-second jumps with ← and →, and previous and next song with ⌘← and ⌘→

#### Scenario: Nothing to play
- **WHEN** no song is loaded
- **THEN** the Playback menu's items are disabled

### Requirement: Standard macOS keys work

⌘Q MUST quit, ⌘W MUST close the window, ⌘M MUST minimise it, ⌘H MUST hide the app, ⌥⌘H MUST hide other apps and ⌃⌘F MUST toggle full screen. In a text field, ⌘X, ⌘C, ⌘V, ⌘A, ⌘Z and ⇧⌘Z MUST cut, copy, paste, select all, undo and redo.

#### Scenario: Quit
- **WHEN** the user presses ⌘Q on any screen
- **THEN** the app quits

#### Scenario: Paste a tag name
- **WHEN** the user presses ⌘V in the new tag's name field
- **THEN** the clipboard's text is inserted at the cursor

### Requirement: Playback keys work anywhere

Space MUST play or pause the loaded song, ← and → MUST jump 10 seconds back and forward, and ⌘← and ⌘→ MUST go to the previous and next song, on every screen. These keys MUST NOT act while the user is typing in a text field.

#### Scenario: Pause from the Library
- **WHEN** a song is playing and the user presses space on the Library screen
- **THEN** the song pauses

#### Scenario: Typing a space
- **WHEN** the user types a space in the search field
- **THEN** a space is typed and playback does not change

### Requirement: Keys open each area

⌘1 MUST open Library, ⌘2 New songs, ⌘3 Personal tags, ⌘4 Sound tags and ⌘5 Sources. ⌘F MUST focus the search field, opening the Library when the current area has none. ⌘K MUST put the cursor in the sidebar's find box. ⌘N MUST create a new set, ⇧⌘N MUST start a new tag and ⌘R MUST update the library.

#### Scenario: Jump to Sources
- **WHEN** the user presses ⌘5 while typing in a field on the Tags screen
- **THEN** the Sources screen opens

#### Scenario: Find a set
- **WHEN** the user presses ⌘K on any screen
- **THEN** typing goes to the sidebar's find box, and the screen beside it does not change

### Requirement: Song lists answer the keyboard

In a song list, ↑ and ↓ MUST move the selection, Return MUST play the selected song, and Esc MUST clear the selection. On a screen with a pending action, such as creating a tag, Esc MUST cancel that action first.

#### Scenario: Play from the keyboard
- **WHEN** the user selects a song with ↓ and presses Return
- **THEN** that song plays from the start

### Requirement: App-wide keys do not take screen keys

App-wide shortcuts MUST NOT use a bare letter or number key, so the tag and sound-tag keys on New songs and the answer keys in a tag's Suggestions keep working. ⌘ shortcuts MUST follow the letter the user's layout shows, not the key's position.

#### Scenario: Tag key still works
- **WHEN** the user presses a tag's number key on New songs
- **THEN** that tag's answer changes and no menu action runs

#### Scenario: Answer key still works
- **WHEN** the user presses 1 in a tag's Suggestions
- **THEN** the selected song is answered Yes and no menu action runs

### Requirement: A click does not change the keys
After a click on a song's row or on a button in it, Space, ←, →, ↑, ↓ and Return MUST do what they do before any click. Return MUST play the selected song and MUST NOT pause it or press the clicked button again. An open menu MUST keep the arrow keys and Return for itself.

#### Scenario: Jump after clicking a row
- **WHEN** a song is playing, the user clicks another song's row and presses →
- **THEN** the playing song jumps 10 seconds forward

#### Scenario: Return after clicking a play button
- **WHEN** the user clicks the play button of Vernal, selects Muladhara with ↓ and presses Return
- **THEN** Muladhara plays from the start

#### Scenario: Return on the playing song
- **WHEN** Vernal is selected, the user clicks its play button and presses Return
- **THEN** Vernal plays from the start and is not paused

#### Scenario: Space after clicking a play button
- **WHEN** Muladhara is playing after the user last clicked the play button of Vernal, and the user presses Space
- **THEN** Muladhara pauses

#### Scenario: In a menu
- **WHEN** a song's menu is open on an item with a submenu and the user presses →
- **THEN** the submenu opens and the playing song does not jump
