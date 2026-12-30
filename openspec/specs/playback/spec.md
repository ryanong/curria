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

### Requirement: Play through the chosen output
Playback MUST use the output chosen in Settings, or the system default when System default is chosen. When the chosen output is missing, playback MUST use the system default and Settings MUST say which output is playing. When it returns, playback MUST use it again. Changing output while a song plays MUST continue from the same position.

#### Scenario: Chosen output unplugged
- **WHEN** "Scarlett 2i2" is chosen but not connected and the user plays a song
- **THEN** it plays through the system default, and Settings says so

#### Scenario: Switch while playing
- **WHEN** a song is playing at 1:30 and the user chooses another output
- **THEN** the song continues from 1:30 on the new output

### Requirement: Next and previous follow the list played from
Starting a song from a list MUST make next and previous follow that list, in the order it was shown, until a song is started from another list. Opening another screen, searching or sorting MUST NOT change it. At either end of the list, next or previous MUST do nothing. While New songs is open, next and previous MUST move between the songs being asked about instead.

#### Scenario: Another screen is open
- **WHEN** the user plays a song from the Library, opens Sources and asks for the next song
- **THEN** the song below it in the Library plays

#### Scenario: Sorted list
- **WHEN** the Library is sorted by tempo and the user plays a song and asks for the next
- **THEN** the song below it in tempo order plays

#### Scenario: From a set
- **WHEN** the user plays the third song of a set and asks for the next song
- **THEN** the fourth song of the set plays, not a suggestion

#### Scenario: Last song
- **WHEN** the last song of the list is loaded and the user asks for the next song
- **THEN** nothing changes

#### Scenario: A song that has gone
- **WHEN** the next song in the list is no longer in the library
- **THEN** the one after it plays

#### Scenario: From a tag's Suggestions
- **WHEN** the user plays the second suggestion of a tag and asks for the next song
- **THEN** the third suggestion plays

### Requirement: Playing outside a list keeps the list
Starting the loaded song again from the player bar or the song details panel MUST keep the list being followed. Starting another song from the song details panel MUST follow the list open beside it.

#### Scenario: Click the player's shape
- **WHEN** a song was played from a set and the user clicks its shape in the player bar
- **THEN** next still plays the set's next song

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

### Requirement: Show where a graph would play from
Pointing at an intensity graph that plays when clicked MUST show a thin white line at the point a click would play from. The line MUST follow the pointer and MUST go when the pointer leaves or something covers the graph. A graph that does not play when clicked MUST NOT show it.

#### Scenario: Point at the player's graph
- **WHEN** the user points three quarters of the way along the graph in the player bar
- **THEN** a white line is there, and clicking plays from three quarters of the way through the song

#### Scenario: Leave the graph
- **WHEN** the pointer leaves the graph
- **THEN** the line is gone

#### Scenario: New songs
- **WHEN** the user points at a graph in the New songs list, where a click opens the song
- **THEN** no line is shown
