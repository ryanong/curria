# Spec Delta

## ADDED Requirements

### Requirement: Play through the chosen output
Playback MUST use the output chosen in Settings, or the system default when System default is chosen. When the chosen output is missing, playback MUST use the system default and Settings MUST say which output is playing. When it returns, playback MUST use it again. Changing output while a song plays MUST continue from the same position.

#### Scenario: Chosen output unplugged
- **WHEN** "Scarlett 2i2" is chosen but not connected and the user plays a song
- **THEN** it plays through the system default, and Settings says so

#### Scenario: Switch while playing
- **WHEN** a song is playing at 1:30 and the user chooses another output
- **THEN** the song continues from 1:30 on the new output
