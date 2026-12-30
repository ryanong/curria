# Spec Delta

## MODIFIED Requirements

### Requirement: Find the next song
With a song selected in the set, and unless Whole library is chosen, the app MUST suggest songs not already in the set, each with a fit from 0 to 100%, best first, in one of three modes. The modes are "Before this song", "After this song" and "Between this and next". A chosen intensity step MUST narrow the suggestions by overall intensity, songs whose key is the same or blends MUST be marked, and a search MUST narrow them too.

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
- **WHEN** the user selects a song and chooses −5 with an empty search
- **THEN** every listed song has a lower overall intensity and none is in the set

#### Scenario: Calmer, within a search
- **WHEN** the user has searched for "flowing and ethereal" and chooses −5
- **THEN** only results of that search that are about that much calmer are listed

#### Scenario: Nothing fits
- **WHEN** no song fits
- **THEN** the app says so

### Requirement: Suggest what comes next
On one line above the listed songs, the suggestions panel MUST show what is chosen in a menu that lets the user choose songs to go before the selected song, songs to follow it, songs to go between it and the next, or the whole library. The choices MUST show whether or not a song is selected. The search MUST be at the top of the panel, above this line. Unless the whole library is chosen, the line MUST name the song or songs the suggestions are fitting to, or ask for one when none is selected. With one song to fit to, a second menu on the line MUST offer Any and the intensity steps, and show which is chosen.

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
- **WHEN** the user chooses +5 and searches "orion", and Orion II is calmer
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
- **WHEN** the user selects a song in a set, chooses −5 and opens Library
- **THEN** Library lists every song, without the menus

#### Scenario: Back to the set
- **WHEN** the user then opens the set again
- **THEN** its song is still selected and the suggestions are back

### Requirement: Whole library beside a set
With Whole library chosen, the selected song MUST NOT affect the songs listed beside the set. The library and searches MUST list the same songs in the same order as on the Library screen, including songs already in the set. Fit, key marks, the intensity steps and how a song's intensity compares MUST NOT show.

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

### Requirement: Choose how much more or less intense
The intensity menu MUST list Any, then every whole step from +10 down to −10. It MUST say in words that +10 is much more intense, +5 more intense, 0 similar, −5 calmer and −10 much calmer. Every step MUST be reachable in the smallest window and with the keyboard.

#### Scenario: Choose a step
- **WHEN** a song is selected in a set and the user chooses +5
- **THEN** the menu shows +5, and the suggestions are narrowed to it

#### Scenario: Back to Any
- **WHEN** +5 is chosen and the user chooses Any
- **THEN** the suggestions are no longer narrowed by intensity

#### Scenario: Smallest window
- **WHEN** the user opens the menu in a 960×600 window
- **THEN** −10 can be reached and chosen

#### Scenario: Another song in the same set
- **WHEN** +5 is chosen and the user selects another song in the set
- **THEN** +5 stays chosen, and is measured from that song

### Requirement: What an intensity step lists
Each step MUST stand for 4 points of overall intensity, on its 0 to 100 scale, from the selected song. A step MUST list the songs within 6 points of the intensity it stands for. +10 MUST also list every song more intense than that, and −10 every calmer one. A song with no intensity MUST NOT be listed while a step is chosen.

#### Scenario: More intense
- **WHEN** the selected song's intensity is 40 and the user chooses +5
- **THEN** songs from 54 to 66 are listed, and songs at 45 and 75 are not

#### Scenario: Similar
- **WHEN** the selected song's intensity is 40 and the user chooses 0
- **THEN** songs from 34 to 46 are listed

#### Scenario: Much more intense
- **WHEN** the selected song's intensity is 40 and the user chooses +10
- **THEN** every song at 74 or above is listed

#### Scenario: Past the end of the scale
- **WHEN** the selected song's intensity is 90 and the user chooses +10
- **THEN** no song is listed, and the app says that nothing fits

#### Scenario: Order
- **WHEN** a step is chosen and the songs have been ranked
- **THEN** the songs it lists are in order of fit, best first
