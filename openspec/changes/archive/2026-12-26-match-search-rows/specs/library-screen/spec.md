# Spec Delta

## ADDED Requirements

### Requirement: Name matches look like library rows
In the Library, a song among name matches MUST have the library's row: play button, title, artist, intensity, tempo, key and length, in the same columns as the sound results. Its type MUST stand in place of its tags. A set MUST use the same columns, with its number of songs under its name, and leave blank what it does not have. Name matches MUST stay in best-match order, with no sorting.

#### Scenario: Play a name match
- **WHEN** the user presses the play button of a song among name matches
- **THEN** it plays, and its row shows it playing as a library row does

#### Scenario: Next name match
- **WHEN** a song played from name matches is followed there by a set and then a song, and the user asks for the next song
- **THEN** the song after the set plays

#### Scenario: A set and a song
- **WHEN** a search matches the set Sunday Wave and the song Sunday Drums
- **THEN** their names, types and lengths line up, and the set has no play button, intensity, tempo or key

### Requirement: Sound results fit their rows
A sound result MUST show its title on one line and its artist and likeness on a second, with no text cut off by the row's height. When there is not room for both, the artist MUST be shortened before the likeness.

#### Scenario: Likeness
- **WHEN** Little Heart by Harold Budd is 58% like the search
- **THEN** its second line reads "Harold Budd · 58% like it"

### Requirement: Narrow song lists leave out columns
When a song list is too narrow for every column, it MUST leave out BPM, then Key, then Tags, then Intensity, until the rest fit. In the Library, the length MUST always be fully visible. Where tags are left out, a set MUST still say it is a set. On a personal tag's screen, the answer buttons MUST NOT be left out.

#### Scenario: Default window
- **WHEN** the window is 1280 wide with the song details open
- **THEN** only BPM is left out, and the length is fully visible

#### Scenario: Smallest window
- **WHEN** the window is 960×600 and a search matches a set
- **THEN** each row shows play, title and length as they apply, and the set's second line begins "Set"

#### Scenario: Widened again
- **WHEN** the list becomes wide enough
- **THEN** the columns return, and the sorting has not changed

### Requirement: No add button without a selected set
The Library and the tag screens MUST NOT offer to add songs to a set or take them out, as no set is selected there. Beside an open set, the suggestions MUST offer it.

#### Scenario: Library
- **WHEN** the user opens Library after working on a set
- **THEN** no row has a + or − button

#### Scenario: A tag
- **WHEN** the user opens a personal tag, its Suggestions or a sound tag
- **THEN** no row has a + or − button

#### Scenario: Beside a set
- **WHEN** the user opens a set
- **THEN** each suggestion has its add button

## MODIFIED Requirements

### Requirement: See a song's intensity
Every song in the list MUST show its intensity from start to end as a shape whose height and colour both follow the intensity, from blue for calm to red for intense, unless the list is too narrow for it. Equal intensity MUST have an equal colour in every song and on every screen. A song without a measured intensity MUST say so rather than look calm.

#### Scenario: Two songs compared
- **WHEN** two songs reach the same intensity at some point
- **THEN** both shapes have the same height and colour there

#### Scenario: Not analyzed yet
- **WHEN** a song has no intensity
- **THEN** its place in the list shows that it has not been measured

#### Scenario: Too narrow
- **WHEN** the list is too narrow for intensity and the user selects a song
- **THEN** the song details show its intensity

### Requirement: Name matches above sound results
With All chosen, the screen MUST list up to five name matches under NAMES, then the sound results under SOUNDS LIKE and the wanted words. When the window is too short for five and a sound result, it MUST list fewer names, but at least one. When there are more name matches than listed, it MUST offer "+N more", which chooses Name. With no name match, the NAMES section MUST NOT be shown. With Name chosen, every name match MUST be listed.

#### Scenario: Seven name matches
- **WHEN** a search has seven name matches, All is chosen and the window is tall enough
- **THEN** five are listed with "+2 more" under them

#### Scenario: Short window
- **WHEN** a search has seven name matches in a 960×600 window
- **THEN** fewer than five are listed, "+N more" counts the rest, and at least one sound result is in sight

#### Scenario: A feel search
- **WHEN** the user searches "warm tribal drums" and no name matches
- **THEN** only SOUNDS LIKE WARM TRIBAL DRUMS is shown
