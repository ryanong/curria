# song-keys Specification

## Purpose

Shows each song's key in the notation the user mixes by, Camelot, musical or both, the same way everywhere, so keys can be compared at a glance while building a set.

## Requirements

### Requirement: Keys are shown as the user chose
Wherever a song's key is shown, it MUST be shown as its Camelot code, its musical key or both, as chosen in Settings. A change MUST apply to every key on screen at once, without an update or analyzing any song again.

#### Scenario: Camelot
- **WHEN** Camelot is chosen and a song is in A minor
- **THEN** its key reads 8A in the lists, in song details and in the player bar

#### Scenario: Musical
- **WHEN** Musical is chosen and a song is in A minor
- **THEN** its key reads Am in the lists, in song details and in the player bar

#### Scenario: Reason for a search result
- **WHEN** Musical is chosen and the user selects a search result in A minor
- **THEN** the reason it matched gives its key as Am

### Requirement: Both keys show in every song list
With Both chosen, every list that shows a song's key MUST show its Camelot code with its musical key below it, neither cut off. This includes the open set and the songs beside it. Row heights, column widths and the columns left out when narrow MUST be the same as with Camelot. Song details and the player bar MUST show the two side by side.

#### Scenario: Building a set
- **WHEN** Both is chosen, a set is open and the window is 960 by 600
- **THEN** a song in B flat minor shows 3A above Bbm, both in the set and in the list beside it

#### Scenario: Song details
- **WHEN** Both is chosen and the user selects a song in A minor
- **THEN** song details shows "8A Am"

### Requirement: Key marks stay with either notation
How two keys mix MUST NOT depend on the notation chosen. Beside an open set, a key that is the same as the selected song's or blends with it MUST be marked under every choice. With Both, the mark MUST cover the two keys.

#### Scenario: Blending keys
- **WHEN** Both is chosen, the selected song is in 8A and a suggestion is in 9A
- **THEN** both 9A and Em are marked as blending

### Requirement: Each musical key has one spelling
Musical keys MUST be spelled C, Db, D, Eb, E, F, F#, G, Ab, A, Bb and B for major, and Cm, C#m, Dm, Ebm, Em, Fm, F#m, Gm, Abm, Am, Bbm and Bm for minor.

#### Scenario: A file spells it another way
- **WHEN** Musical is chosen and a song's key comes from its file as "G#m"
- **THEN** its key reads Abm

### Requirement: Keys from files follow the choice
When curria is not sure of a song's key and shows the one from its file, that key MUST be shown as chosen, whether the file gives a musical key or a Camelot code. A file's key that cannot be read as either MUST be shown as it is.

#### Scenario: A musical key in the file
- **WHEN** Camelot is chosen and a song's key comes from its file as "Cm"
- **THEN** its key reads 5A

#### Scenario: Not a key
- **WHEN** a song's key comes from its file as "atonal"
- **THEN** its key reads "atonal" under every choice

### Requirement: Keys sort round the wheel
Sorting by key, in a list or within a set's sections, MUST order songs 1A, 1B, 2A, 2B and so on to 12B under every choice. Ascending, songs with no key MUST come first, and keys that cannot be read MUST come last.

#### Scenario: Numbers in order
- **WHEN** the user sorts songs in 10A, 2A and 1B by key
- **THEN** they are listed 1B, 2A, 10A

#### Scenario: Musical keys
- **WHEN** Musical is chosen and the user sorts songs in Am, Abm and Em by key
- **THEN** they are listed Abm, Am, Em
