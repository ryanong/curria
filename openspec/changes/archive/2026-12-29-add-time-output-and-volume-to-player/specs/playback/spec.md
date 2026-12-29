# Spec Delta

## ADDED Requirements

### Requirement: The player shows the time and the length
While a song is loaded, the player bar MUST show the time reached and the song's length, and the time MUST follow playing, pausing and jumping.

#### Scenario: Playing
- **WHEN** a song of 6:04 has played to 1:32
- **THEN** the player bar shows 1:32 and 6:04

#### Scenario: Jump
- **WHEN** the song is at 1:32 and the user presses →
- **THEN** the player bar shows 1:42

#### Scenario: Smallest window
- **WHEN** the window is 960 by 600
- **THEN** the time, the length, the output and the volume are all shown

### Requirement: Choose the output from the player
The player bar MUST offer the available sound outputs and System default, with the one chosen marked. Choosing one MUST do the same as choosing it in Settings.

#### Scenario: Switch to an interface
- **WHEN** a song is playing at 1:30 and the user chooses "Scarlett 2i2" in the player bar
- **THEN** the song continues from 1:30 on it, and Settings shows it chosen

#### Scenario: Plugged in since
- **WHEN** the user connects headphones and then opens the player's outputs
- **THEN** the headphones are listed

### Requirement: Volume
The player bar MUST have a volume from silent to full, where full plays the song as it is. A change MUST be heard at once, MUST apply to every song played in the app, and MUST NOT change the computer's volume.

#### Scenario: Turn it down
- **WHEN** the user moves the volume down while a song plays
- **THEN** the song is quieter at once and keeps its place

#### Scenario: Next song
- **WHEN** the volume is at half and the next song starts
- **THEN** it plays at half

#### Scenario: Arrow keys after the slider
- **WHEN** the user drags the volume, lets go and presses →
- **THEN** the song jumps 10 seconds forward and the volume does not change
