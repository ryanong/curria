# artist-and-album-views Specification

## Purpose

Let the user go from a song to everything the library has by its artist or from its album, and see how those songs are used in sets and tagged.

## Requirements

### Requirement: Go to a song's artist or album
A song's menu MUST offer Go to artist and Go to album, which open the Library narrowed to that artist's songs or that album's, with the song still selected, no search and the Every song filter. An item MUST be disabled when the song does not say its artist or album. Artist names MUST match whole, ignoring case. Albums with the same title by different artists MUST be kept apart.

#### Scenario: From a set
- **WHEN** the user right-clicks Little Heart by Harold Budd in a set and chooses Go to artist
- **THEN** the Library opens with only Harold Budd's songs, and Little Heart is selected

#### Scenario: No album
- **WHEN** a song has no album
- **THEN** Go to album is disabled in its menu

#### Scenario: Same title
- **WHEN** two artists each have an album called Remixes and the user goes to one
- **THEN** only that artist's Remixes is listed

### Requirement: Work within the narrowed Library
The narrowed Library MUST keep its rows, sorting, search, filters and playback, all on the narrowed songs only. A chip MUST name the artist or album, and clearing it MUST bring back the whole Library with the song still selected. The narrowing MUST stay while the user visits other areas, and MUST be gone when the app is reopened.

#### Scenario: Search within an artist
- **WHEN** the Library is narrowed to Harold Budd and the user searches "warm piano"
- **THEN** only Harold Budd's songs are among the results, and no set is listed

#### Scenario: Clear
- **WHEN** the user clears the chip
- **THEN** every song is listed, and the selected song is still selected

#### Scenario: Next song
- **WHEN** a song played from the narrowed Library ends or the user asks for the next one
- **THEN** the next of the narrowed songs plays

### Requirement: What the library says about them
Above the narrowed list, a line MUST give the number of songs, how many of them are used in sets, those sets with how many each has, most first, and up to two tags they most often have, fully or partly. Copies of one song MUST count once. Choosing a set or tag there MUST open it. Sets that do not fit MUST be counted as "+N more". The line MUST follow changes to sets and tags.

#### Scenario: Used in sets
- **WHEN** Harold Budd has 4 songs, two in Sunday Wave and one of those also in Friday
- **THEN** the line reads "4 songs, 2 used in sets: Sunday Wave (2), Friday (1)"

#### Scenario: Not used yet
- **WHEN** none of an artist's songs is in a set
- **THEN** the line says they are not in a set yet

#### Scenario: Copies
- **WHEN** the library has two copies of one song by an artist and no other
- **THEN** both are listed, and the line counts 1 song

#### Scenario: Added to a set
- **WHEN** the user adds one of the listed songs to Friday
- **THEN** the line counts it in Friday
