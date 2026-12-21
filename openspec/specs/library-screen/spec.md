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

### Requirement: Answer about the playing song
When the playing song has an unrated suggestion, the player MUST ask whether it feels like that tag and offer Yes, Partly and No. The answer MUST be saved as a rating and MUST be possible to undo. The player MUST also let the user add any existing tag or a new one to the song.

#### Scenario: Partly
- **WHEN** the player asks "Does it also feel STILL?" and the user answers Partly
- **THEN** the song is partly STILL, and the player shows it

#### Scenario: Answer undone
- **WHEN** the user undoes the answer
- **THEN** the rating is withdrawn and the question is asked again

#### Scenario: New tag
- **WHEN** the user adds a tag that does not exist yet
- **THEN** the tag is created and the song belongs to it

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
