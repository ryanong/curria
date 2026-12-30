# library-screen Specification

## Purpose

The Library screen: find songs by feel, see how each one moves, hear it, and tell curria what it feels like.

## Requirements

### Requirement: See a song's intensity
Every song in the list MUST show its intensity from start to end as a shape whose height and colour both follow the intensity, from blue for calm to red for intense, unless the list is too narrow for it. Equal intensity MUST have an equal colour in every song and on every screen, except in the dimmed part of the loaded song. A song without a measured intensity MUST say so rather than look calm.

#### Scenario: Two songs compared
- **WHEN** two songs that are not loaded reach the same intensity at some point
- **THEN** both shapes have the same height and colour there

#### Scenario: Not analyzed yet
- **WHEN** a song has no intensity
- **THEN** its place in the list shows that it has not been measured

#### Scenario: Too narrow
- **WHEN** the list is too narrow for intensity and the user selects a song
- **THEN** the song details show its intensity

### Requirement: Play from the shape
Clicking a point on a song's shape MUST play that song from that point. While a song is loaded, its position MUST be visible on its shape wherever it is shown. With the keyboard, activating a shape MUST play the song from the start.

#### Scenario: Click three quarters along
- **WHEN** the user clicks three quarters along a 4-minute song's shape
- **THEN** the song plays from 3 minutes, and the playhead is there

### Requirement: Tags are the user's own
The app MUST show only tags the user has created, in the user's spelling, and MUST NOT name or assume any movement or DJ method. Each tag MUST have one colour used everywhere, and the colour MUST NOT be the only way to tell which tag it is.

#### Scenario: Empty library of tags
- **WHEN** the user has created no tags
- **THEN** no tag is suggested or shown, and the app offers to create one

### Requirement: Library size in hours
The library's header MUST give its number of songs and their total length in hours, rounded down.

#### Scenario: Header
- **WHEN** the library holds 1,011 songs lasting 86 hours 40 minutes in all
- **THEN** the header reads "1,011 songs · 86 hours"

### Requirement: Tag the playing song
The player MUST let the user add any existing tag or a new one to the playing song, and MUST let the user undo the last rating.

#### Scenario: New tag
- **WHEN** the user adds a tag that does not exist yet
- **THEN** the tag is created and the song belongs to it

#### Scenario: No question in the player
- **WHEN** the playing song has an unrated suggestion
- **THEN** the player bar does not ask about it

### Requirement: Choose what a search shows
The search box MUST offer All, Name and Feel, with the number of name matches on Name and of sound results on Feel. Beside a set it MUST offer them only while there is a search. Choosing one MUST change only what is shown, not run the search again. The choice MUST be All each time the app opens.

#### Scenario: Name only
- **WHEN** the user searches "sunday drums" and chooses Name
- **THEN** only name matches are listed

#### Scenario: Back to All
- **WHEN** the user chose Feel and reopens the app
- **THEN** All is chosen

#### Scenario: Beside a set
- **WHEN** a set is open and the search is empty
- **THEN** All, Name and Feel are not shown until the user types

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

### Requirement: Open a name match
Choosing a song among name matches MUST select it as any listed song is selected. Choosing a set MUST open the set. A set row MUST show its number of songs and length.

#### Scenario: A set
- **WHEN** the user chooses Sunday Wave among name matches
- **THEN** the set Sunday Wave opens

### Requirement: Filters out of the way
The Every song, Untagged and Not in a set filters MUST sit behind one Filters button beside the search box. The filter for every song MUST be named "Every song", apart from All in the search box. The filters, the tag filter included, MUST apply only in the Library: beside a set they MUST hide nothing, and they MUST apply again back in the Library.

#### Scenario: Untagged
- **WHEN** the user opens Filters and chooses Untagged
- **THEN** both sections list only untagged songs

#### Scenario: A set opened with a filter on
- **WHEN** Not in a set is chosen in the Library and the user opens a set
- **THEN** the songs beside it include those in other sets, and Not in a set applies again back in the Library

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

### Requirement: See how far a song has played
Wherever the loaded song's shape shows, on any screen and in the player bar, it MUST have a line where the song is, and the part still to come MUST be dimmed, whether the song is playing or paused. The set's picture MUST show the line without dimming any part. The shape of any other song MUST NOT be dimmed.

#### Scenario: The same on every screen
- **WHEN** a song in a set is a quarter played, and its shape shows in the set's rows, the song details, the Library and the player bar
- **THEN** each shape has a line a quarter along, with full colour before it and dimmed colour after it

#### Scenario: Paused
- **WHEN** the user pauses a song halfway
- **THEN** its shapes keep the line halfway and, outside the set's picture, stay dimmed after it

#### Scenario: Details of a song that is not loaded
- **WHEN** one song is playing and the user selects another
- **THEN** the song details show the selected song's shape in full colour, without a line

#### Scenario: The set's picture
- **WHEN** the second song of a set is a quarter played
- **THEN** the set's picture has a line a quarter along that song, and shows every song in full colour, before and after the line

#### Scenario: Another song starts
- **WHEN** a song ends and the next one starts
- **THEN** the first song's shapes are back in full colour, and the line is on the next song's
