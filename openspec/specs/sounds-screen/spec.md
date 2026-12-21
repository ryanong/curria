# sounds-screen Specification

## Purpose

The Sounds screen: find a sound in curria's vocabulary, see which songs have it, and tag them all at once.

## Requirements

### Requirement: Starter vocabulary when empty
With the search empty, the screen MUST show the vocabulary in its groups.

#### Scenario: Open the screen
- **WHEN** the user opens Sounds
- **THEN** terms are shown under groups such as Instruments, Vocals and Texture

### Requirement: Typing filters terms
Typing MUST filter the vocabulary terms, not songs, and MUST NOT offer the typed text as a term. Each listed term MUST show how many songs would have it.

#### Scenario: Type trib
- **WHEN** the user types `trib`
- **THEN** only terms containing it, such as "tribal drums", are listed, each with its song count

### Requirement: Preview a term
Picking a term MUST list its songs from most to least alike, playable, and the number listed MUST equal its song count.

#### Scenario: Pick a term
- **WHEN** the user picks "female vocal" showing 87 songs
- **THEN** 87 songs are listed, most alike first

### Requirement: Save and remove
The user MUST be able to save a previewed term as a sound tag and remove a saved one. Saved terms MUST be marked in the list.

#### Scenario: Save
- **WHEN** the user saves "female vocal"
- **THEN** it is marked saved and its songs have the sound tag

### Requirement: A sound tag's songs
Opening a saved sound tag MUST list its songs, most alike first, each with its likeness and a switch that turns the sound tag off or on for that song, beside the song details panel.

#### Scenario: Switch off from the list
- **WHEN** the user opens "tribal drums" and switches it off for one song
- **THEN** that song's switch shows off, and the song no longer has the sound tag

### Requirement: Saved terms first
With the search empty, the user's saved sound tags MUST be listed in their own group above the vocabulary groups.

#### Scenario: Two saved
- **WHEN** the user has saved "tribal drums" and "female vocal" and opens Find a sound
- **THEN** both are listed first, marked saved

### Requirement: Say which sounds are listed
Finding a sound MUST say that only sounds curria has learned to recognise are listed.

#### Scenario: Searching for an unknown sound
- **WHEN** the user searches for a sound curria cannot recognise
- **THEN** no sound is listed, and the note says only recognised sounds are listed
