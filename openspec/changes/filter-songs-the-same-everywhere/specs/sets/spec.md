# Spec Delta

## MODIFIED Requirements

### Requirement: Find the next song
With a song selected in the set, and unless Whole library is chosen, the app MUST suggest songs not already in the set, each with a fit from 0 to 100%, best first, in one of three modes. The modes are "Before this song", "After this song" and "Between this and next". The filters that are on MUST narrow the suggestions, songs whose key is the same or blends MUST be marked, and a search MUST narrow them too.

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
On one line above the listed songs, the suggestions panel MUST show what is chosen in a menu that lets the user choose songs to go before the selected song, songs to follow it, songs to go between it and the next, or the whole library. The choices MUST show whether or not a song is selected. The search MUST be at the top of the panel, above this line, and the filters below it. Unless the whole library is chosen, the line MUST name the song or songs the suggestions are fitting to, or ask for one when none is selected.

#### Scenario: Smallest window
- **WHEN** a song is selected in a 960×600 window with an empty search
- **THEN** at least five suggestions are in sight

#### Scenario: Between two songs
- **WHEN** the user picks a song that has a song after it and chooses "Between this and next"
- **THEN** both songs are named, and the suggestions suit both

#### Scenario: No song selected
- **WHEN** a set is open and none of its songs is selected
- **THEN** Before this song, After this song and Whole library can be chosen, and Between this and next is unavailable

### Requirement: Suggestions only beside an open set
The menu of what to list, and the fit, order and key marks that go with it, MUST appear only beside an open set. Anywhere else, songs MUST be listed as if no song were selected in a set.

#### Scenario: Back to Library
- **WHEN** the user selects a song in a set, chooses intensity 3 and opens Library
- **THEN** Library is not narrowed by intensity and has no menu of what to list

#### Scenario: Back to the set
- **WHEN** the user then opens the set again
- **THEN** its song is still selected, intensity 3 is still chosen and the suggestions are back

### Requirement: Whole library beside a set
With Whole library chosen, the selected song MUST NOT affect the songs listed beside the set. The library and searches MUST list the same songs in the same order as on the Library screen with the same filters, including songs already in the set. The filters MUST still show and narrow the list. Fit, key marks and how a song's intensity compares MUST NOT show.

#### Scenario: Search by feel
- **WHEN** Ke Ahi is selected, Whole library is chosen and the user searches for "flowing and ethereal"
- **THEN** the results by feel are those the Library screen gives for that search, in the same order

#### Scenario: Without a search
- **WHEN** Ke Ahi is selected no filter is on and the user chooses Whole library with an empty search
- **THEN** every song in the library is listed, not ordered by likeness to Ke Ahi

#### Scenario: Name match
- **WHEN** Whole library is chosen and the user searches "orion", and Orion is song 3 of the set
- **THEN** Orion is marked as in the set at song 3, without a fit or "calmer"

#### Scenario: With a filter
- **WHEN** Whole library is chosen and the user chooses intensity 3
- **THEN** only songs at level 3 are listed, in the Library's order
