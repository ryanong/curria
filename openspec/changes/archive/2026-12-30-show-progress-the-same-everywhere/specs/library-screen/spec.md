# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
