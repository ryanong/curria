# library-screen Specification

## Purpose

The Library screen: find songs by feel, see how each one moves, hear it, and tell curria what it feels like.

## Requirements

### Requirement: See a song's intensity
Every song in the list MUST show its intensity from start to end as a shape whose height and colour both follow the intensity, from blue for calm to red for intense. Equal intensity MUST have an equal colour in every song and on every screen. A song without a measured intensity MUST say so rather than look calm.

#### Scenario: Two songs compared
- **WHEN** two songs reach the same intensity at some point
- **THEN** both shapes have the same height and colour there

#### Scenario: Not analyzed yet
- **WHEN** a song has no intensity
- **THEN** its place in the list shows that it has not been measured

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
The search box MUST offer All, Name and Feel, with the number of name matches on Name and of sound results on Feel. Choosing one MUST change only what is shown, not run the search again. The choice MUST be All each time the app opens.

#### Scenario: Name only
- **WHEN** the user searches "sunday drums" and chooses Name
- **THEN** only name matches are listed

#### Scenario: Back to All
- **WHEN** the user chose Feel and reopens the app
- **THEN** All is chosen

### Requirement: Name matches above sound results
With All chosen, the screen MUST list up to five name matches under NAMES, then the sound results under SOUNDS LIKE and the wanted words. When there are more than five name matches, it MUST offer "+N more", which chooses Name. With no name match, the NAMES section MUST NOT be shown. With Name chosen, every name match MUST be listed.

#### Scenario: Seven name matches
- **WHEN** a search has seven name matches and All is chosen
- **THEN** five are listed with "+2 more" under them

#### Scenario: A feel search
- **WHEN** the user searches "warm tribal drums" and no name matches
- **THEN** only SOUNDS LIKE WARM TRIBAL DRUMS is shown

### Requirement: Open a name match
Choosing a song among name matches MUST select it as any listed song is selected. Choosing a set MUST open the set. A set row MUST show its number of songs and length.

#### Scenario: A set
- **WHEN** the user chooses Sunday Wave among name matches
- **THEN** the set Sunday Wave opens

### Requirement: Filters out of the way
The Every song, Untagged and Not in a set filters MUST sit behind one Filters button beside the search box. The filter for every song MUST be named "Every song", apart from All in the search box.

#### Scenario: Untagged
- **WHEN** the user opens Filters and chooses Untagged
- **THEN** both sections list only untagged songs
