# media-keys Specification

## Purpose

Let the user control curria's playback with the Mac's media keys, headphones and Control Center, without switching to its window.

## Requirements

### Requirement: Media keys control playback
Once a song has been played, the play/pause, next and previous media keys MUST do what Space, ⌘→ and ⌘← do. They MUST work while curria is in the background and while the user is typing. They MUST NOT need a macOS permission.

#### Scenario: Pause from another app
- **WHEN** a song is playing, another app is in front and the user presses the play/pause key
- **THEN** the song pauses at its position

#### Scenario: While typing
- **WHEN** a song is playing, the user is typing in the search field and presses the next key
- **THEN** the next song plays and the typed text does not change

#### Scenario: Teaching a tag
- **WHEN** the user plays a song from a tag's Suggestions and presses the next key
- **THEN** the next suggestion plays, and the current one is not answered

### Requirement: Separate play, pause and stop commands
A play command MUST only start or resume, and a pause command MUST only pause. A stop command MUST pause and keep the position.

#### Scenario: Pause twice
- **WHEN** a paused song receives a pause command
- **THEN** it stays paused

#### Scenario: Stop
- **WHEN** a song is playing at 1:30 and a stop command arrives
- **THEN** it pauses, and playing again continues from 1:30

### Requirement: Other apps keep the keys until curria plays
curria MUST NOT take the media keys before a song has been played in it.

#### Scenario: Just opened
- **WHEN** Music is playing, and curria is opened but has played nothing
- **THEN** the play/pause key pauses Music

### Requirement: The loaded song shows in Now Playing
macOS's Now Playing MUST show the loaded song's title, artist, length, position and whether it is playing, and MUST follow every change to them. A song that could not be played MUST NOT be shown.

#### Scenario: Next song
- **WHEN** the next song starts
- **THEN** Now Playing shows its title and artist, from its start

#### Scenario: Jump
- **WHEN** the user jumps 10 seconds forward
- **THEN** the position in Now Playing moves with it

#### Scenario: End of the song
- **WHEN** a song reaches its end
- **THEN** Now Playing shows it paused at its start, and the play key plays it again
