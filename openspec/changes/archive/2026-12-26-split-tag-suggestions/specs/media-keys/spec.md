# Spec Delta

## MODIFIED Requirements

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
