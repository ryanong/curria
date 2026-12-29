# Spec Delta

## ADDED Requirements

### Requirement: Whole library beside a set
With Whole library chosen, the selected song MUST NOT affect the songs listed beside the set. The library and searches MUST list the same songs in the same order as on the Library screen, including songs already in the set. Fit, key marks, Similar, More intense and Calmer MUST NOT show.

#### Scenario: Search by feel
- **WHEN** Ke Ahi is selected, Whole library is chosen and the user searches for "flowing and ethereal"
- **THEN** the results by feel are those the Library screen gives for that search, in the same order

#### Scenario: Without a search
- **WHEN** Ke Ahi is selected and the user chooses Whole library with an empty search
- **THEN** every song in the library is listed, not ordered by likeness to Ke Ahi

#### Scenario: Name match
- **WHEN** Whole library is chosen and the user searches "orion", and Orion is song 3 of the set
- **THEN** Orion is marked as in the set at song 3, without a fit or "calmer"

### Requirement: Whole library keeps the place in the set
Choosing Whole library MUST keep the set's selected song, and a song added from the list MUST still go after it.

#### Scenario: Add from a search
- **WHEN** the fourth song is selected, Whole library is chosen and the user adds a search result with its add button
- **THEN** the result becomes the fifth song of the same section

### Requirement: Whole library stays chosen
Whole library MUST stay chosen when the user selects another song, opens another set or reopens the app, until they choose another.

#### Scenario: Another song
- **WHEN** Whole library is chosen and the user selects another song in the set
- **THEN** the listed songs do not change

#### Scenario: Reopen the app
- **WHEN** Whole library is chosen and the user reopens the app and opens a set
- **THEN** Whole library is still chosen

#### Scenario: Suggestions again
- **WHEN** the user then selects a song and chooses After this song
- **THEN** the suggestions are ordered by likeness to that song

### Requirement: Add before the selected song
With Before this song chosen, a song added from the list MUST go before the set's selected song, in the same section.

#### Scenario: Add from Before this song
- **WHEN** the fourth song is selected, Before this song is chosen and the user adds a suggestion with its add button
- **THEN** the suggestion becomes the fourth song, and the song that was fourth follows it

## MODIFIED Requirements

### Requirement: Find the next song
With a song selected in the set, and unless Whole library is chosen, the app MUST suggest songs not already in the set, each with a fit from 0 to 100%, best first, in one of three modes. The modes are "Before this song", "After this song" and "Between this and next". Similar, More intense and Calmer MUST narrow the suggestions by overall intensity, songs whose key is the same or blends MUST be marked, and a search MUST narrow them too.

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
- **WHEN** the user selects a song and chooses Calmer with an empty search
- **THEN** every listed song has a lower overall intensity and none is in the set

#### Scenario: Calmer, within a search
- **WHEN** the user has searched for "flowing and ethereal" and chooses Calmer
- **THEN** only results of that search that are calmer are listed

#### Scenario: Nothing fits
- **WHEN** no song fits
- **THEN** the app says so

### Requirement: Suggest what comes next
On one line above the listed songs, the suggestions panel MUST show what is chosen in a menu that lets the user choose songs to go before the selected song, songs to follow it, songs to go between it and the next, or the whole library. The choices MUST show whether or not a song is selected. The search MUST be at the top of the panel, above this line. Unless the whole library is chosen, the line MUST name the song or songs the suggestions are fitting to, or ask for one when none is selected. With one song to fit to, a second menu on the line MUST offer Any, Similar, More intense and Calmer.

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
- **WHEN** the user chooses More intense and searches "orion", and Orion II is calmer
- **THEN** Orion II is listed among name matches, shown as calmer

#### Scenario: A name match already in the set
- **WHEN** the user searches "orion" and Orion is song 3 of the set
- **THEN** Orion is listed, marked as in the set at song 3

#### Scenario: No sets beside a set
- **WHEN** the user searches "sunday" beside a set
- **THEN** the set Sunday Wave is not listed

### Requirement: Name matches beside a set look like suggestions
Beside a set, a name match MUST use the suggestions' row and columns, including the add button. Its second line MUST say how it fits the selected song, unless Whole library is chosen, and, when it is in the set, its place there.

#### Scenario: Add a name match
- **WHEN** the user searches "orion" beside a set and presses Orion II's add button
- **THEN** Orion II is added to the set as a suggestion would be

#### Scenario: Already in the set
- **WHEN** Orion is song 3 of the set and is a name match
- **THEN** its second line says "in set · song 3" and its button takes it out

### Requirement: Suggestions only beside an open set
The menus of what to list, and the narrowing, order and key marks that go with them, MUST appear only beside an open set. Anywhere else, songs MUST be listed as if no song were selected in a set.

#### Scenario: Back to Library
- **WHEN** the user selects a song in a set, chooses Calmer and opens Library
- **THEN** Library lists every song, without the menus

#### Scenario: Back to the set
- **WHEN** the user then opens the set again
- **THEN** its song is still selected and the suggestions are back
