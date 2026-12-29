# hidden-songs Specification

## Purpose

Let the user put away songs they no longer want to use, so that they stop turning up, without losing what is known about them or changing the DJ app or Music.

## Requirements

### Requirement: Hide a song
The user MUST be able to hide a song from its menu wherever it is listed. A hidden song MUST NOT appear in the Library, its artist and album lists, search, suggestions, tag pages or New songs, nor be counted in them. Only the song chosen MUST be hidden, not its copies. If it is playing, it MUST play on.

#### Scenario: Hide from the Library
- **WHEN** the user hides Love Song from the Library
- **THEN** it leaves the Library, the number of songs falls by one, and searching "love song" does not find it

#### Scenario: Not suggested
- **WHEN** Love Song is hidden and the user selects a song it would follow well in a set
- **THEN** Love Song is not among the suggestions

#### Scenario: A copy
- **WHEN** the library has two copies of Love Song and the user hides one
- **THEN** the other is still listed

### Requirement: Undo hiding
After a song is hidden, a message MUST name it, with Undo. Undo MUST show the song again everywhere it was.

#### Scenario: Undo
- **WHEN** the user hides Love Song and presses Undo
- **THEN** Love Song is back in the Library and in search

### Requirement: A hidden song keeps what it has
Hiding a song MUST keep its personal tags, sound tags, set places and measurements, and its answers MUST still teach curria. Hiding MUST NOT change the song in the home or its file.

#### Scenario: Still teaches
- **WHEN** Love Song is FLOWING and the user hides it
- **THEN** curria still learns FLOWING from it, and its genre field is unchanged

#### Scenario: Shown again
- **WHEN** the user shows Love Song again
- **THEN** it is FLOWING as before

### Requirement: Hidden until shown again
A hidden song MUST stay hidden through updates, new analyses and reopening the app, until the user shows it again.

#### Scenario: Update
- **WHEN** Love Song is hidden, still in the home, and the user updates
- **THEN** Love Song is still hidden

### Requirement: See hidden songs
The user MUST be able to open a list of the hidden songs, the one hidden latest first, play each, and show it again. A song shown again MUST leave the list. With none hidden, the list MUST say so.

#### Scenario: Show again
- **WHEN** the user opens the hidden songs and chooses Show again for Love Song
- **THEN** Love Song leaves the list and is back in the Library

#### Scenario: None
- **WHEN** no song is hidden
- **THEN** the list says that no songs are hidden
