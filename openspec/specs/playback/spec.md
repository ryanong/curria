# playback Specification

## Purpose

Let the user hear any song in the library from inside the app, starting at the moment they want to hear.

## Requirements

### Requirement: Play a song from any point
The app MUST play a song from its start or from a chosen point, and let the user pause, resume and jump to another point. Starting a song MUST stop the one that was playing. Playback MUST continue while the user moves between screens, and MUST NOT make the window stall.

#### Scenario: Play from a point
- **WHEN** the user chooses the middle of a 6-minute song
- **THEN** it plays from 3 minutes in

#### Scenario: One song at a time
- **WHEN** a song is playing and the user plays another
- **THEN** the first stops and the second starts

#### Scenario: Changing screen
- **WHEN** a song is playing and the user opens Tags
- **THEN** it keeps playing

#### Scenario: End of the song
- **WHEN** a song reaches its end
- **THEN** playback stops, and playing again starts from the beginning

### Requirement: Playback problems are reported
When a song cannot be played, the app MUST say why and stay usable.

#### Scenario: File missing
- **WHEN** the user plays a song whose file is no longer there
- **THEN** the app says the file cannot be found, and no other song is affected

#### Scenario: Output lost
- **WHEN** the headphones are unplugged and no output remains
- **THEN** playback pauses at its position and the app says so
