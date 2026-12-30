# Spec Delta

## MODIFIED Requirements

### Requirement: Find the next song
With a song selected in the set, and unless Whole library is chosen, the app MUST suggest songs not already in the set, each with a fit from 0 to 100%, best first, in one of three modes. The modes are "Before this song", "After this song" and "Between this and next". A chosen intensity level MUST narrow the suggestions to songs at that level, songs whose key is the same or blends MUST be marked, and a search MUST narrow them too.

#### Scenario: After this song
- **WHEN** the user selects Ke Ahi and chooses After this song
- **THEN** the suggestions are ordered by likeness to Ke Ahi, none is in the set

#### Scenario: Before this song
- **WHEN** the user selects Ke Ahi and chooses Before this song
- **THEN** a song that ends like Ke Ahi starts ranks above one that only starts like it

#### Scenario: Between this and next
- **WHEN** Ke Ahi is followed by Odo and the user chooses Between this and next
- **THEN** a song that starts like Ke Ahi ends and ends like Odo starts ranks above one that is only like Ke Ahi

#### Scenario: Last song
- **WHEN** the selected song is the last in the set
- **THEN** Between this and next is unavailable and After this song is used

#### Scenario: Calmer, without a search
- **WHEN** the user selects a song at level 6 and chooses intensity 3 with an empty search
- **THEN** every listed song is at level 3 and none is in the set

#### Scenario: Calmer, within a search
- **WHEN** the user has searched for "flowing and ethereal" and chooses intensity 3
- **THEN** only results of that search at level 3 are listed

#### Scenario: Nothing fits
- **WHEN** no song fits
- **THEN** the app says so

### Requirement: Suggest what comes next
On one line above the listed songs, the suggestions panel MUST show what is chosen in a menu that lets the user choose songs to go before the selected song, songs to follow it, songs to go between it and the next, or the whole library. The choices MUST show whether or not a song is selected. The search MUST be at the top of the panel, above this line. Unless the whole library is chosen, the line MUST name the song or songs the suggestions are fitting to, or ask for one when none is selected. With one song to fit to, a second menu on the line MUST offer Any and the intensity levels, and show which is chosen.

#### Scenario: Smallest window
- **WHEN** a song is selected in a 960×600 window with an empty search
- **THEN** at least five suggestions are in sight

#### Scenario: Between two songs
- **WHEN** the user picks a song that has a song after it and chooses "Between this and next"
- **THEN** both songs are named, and the suggestions suit both

#### Scenario: No song selected
- **WHEN** a set is open and none of its songs is selected
- **THEN** Before this song, After this song and Whole library can be chosen, and Between this and next is unavailable

### Requirement: Name matches beside a set
With a song selected in the set, a search's name matches MUST NOT be narrowed by fit or by being in the set. Each MUST show how it fits the selected song, unless Whole library is chosen. A song already in the set MUST be marked with its place. Sets MUST NOT be listed. Sound results MUST still be narrowed as suggestions are, unless Whole library is chosen.

#### Scenario: A name match that does not fit
- **WHEN** the user chooses intensity 8 and searches "orion", and Orion II is at level 3, calmer than the selected song
- **THEN** Orion II is listed among name matches, shown as calmer

#### Scenario: A name match already in the set
- **WHEN** the user searches "orion" and Orion is song 3 of the set
- **THEN** Orion is listed, marked as in the set at song 3

#### Scenario: No sets beside a set
- **WHEN** the user searches "sunday" beside a set
- **THEN** the set Sunday Wave is not listed

### Requirement: Suggestions only beside an open set
The menus of what to list, and the narrowing, order and key marks that go with them, MUST appear only beside an open set. Anywhere else, songs MUST be listed as if no song were selected in a set.

#### Scenario: Back to Library
- **WHEN** the user selects a song in a set, chooses intensity 3 and opens Library
- **THEN** Library lists every song, without the menus

#### Scenario: Back to the set
- **WHEN** the user then opens the set again
- **THEN** its song is still selected and the suggestions are back

### Requirement: Whole library beside a set
With Whole library chosen, the selected song MUST NOT affect the songs listed beside the set. The library and searches MUST list the same songs in the same order as on the Library screen, including songs already in the set. Fit, key marks, the intensity levels and how a song's intensity compares MUST NOT show.

#### Scenario: Search by feel
- **WHEN** Ke Ahi is selected, Whole library is chosen and the user searches for "flowing and ethereal"
- **THEN** the results by feel are those the Library screen gives for that search, in the same order

#### Scenario: Without a search
- **WHEN** Ke Ahi is selected and the user chooses Whole library with an empty search
- **THEN** every song in the library is listed, not ordered by likeness to Ke Ahi

#### Scenario: Name match
- **WHEN** Whole library is chosen and the user searches "orion", and Orion is song 3 of the set
- **THEN** Orion is marked as in the set at song 3, without a fit or "calmer"

## ADDED Requirements

### Requirement: Choose an intensity level
The intensity menu MUST list Any, then the levels 1 to 10, saying that 1 is the calmest and 10 the most intense. Any MUST be chosen when a set is opened. The level of the selected song MUST be marked, whichever is chosen. Every level MUST be reachable in the smallest window and with the keyboard.

#### Scenario: Where the selected song is
- **WHEN** the selected song is at level 6 and the user opens the menu
- **THEN** 6 is marked as this song's level

#### Scenario: Selected song not measured
- **WHEN** the selected song has no intensity
- **THEN** no level is marked, and every level can still be chosen

#### Scenario: Another song in the same set
- **WHEN** 7 is chosen and the user selects another song in the set
- **THEN** 7 stays chosen, and the mark moves to the other song's level

#### Scenario: Any to begin with
- **WHEN** 7 is chosen and the user opens another set
- **THEN** Any is chosen, and its suggestions are not narrowed by intensity

#### Scenario: Back to Any
- **WHEN** 7 is chosen and the user chooses Any
- **THEN** the suggestions are no longer narrowed by intensity

### Requirement: What an intensity level lists
The levels MUST split overall intensity evenly between the calmest and the most intense colour, with everything beyond either end in the level at that end. A level MUST list only the songs at it, in order of fit. A song with no intensity MUST NOT be listed while a level is chosen.

#### Scenario: One level
- **WHEN** the user chooses 7
- **THEN** only songs at level 7 are listed, whatever the selected song's level

#### Scenario: Same level, same colour range
- **WHEN** a song's overall intensity is at or past the reddest colour
- **THEN** it is at level 10

## REMOVED Requirements

### Requirement: Choose how much more or less intense
**Reason**: The menu now chooses an intensity, not a difference from the selected song.
**Migration**: Choose a level above or below the one marked as this song's.

### Requirement: What an intensity step lists
**Reason**: Steps are replaced by levels.
**Migration**: None.
