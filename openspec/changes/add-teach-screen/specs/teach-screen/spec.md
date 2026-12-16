## Purpose

Teach curria one tag quickly: hear a short run of chosen songs and answer Yes, Partly or No, without leaving the keyboard.

## ADDED Requirements

### Requirement: A run of up to ten songs
The screen MUST ask about one tag for up to ten songs the user has not rated for it, one at a time. The songs and their order MUST NOT change during the run. Copies of one song MUST be asked about once. Each song MUST start playing partway in when it comes up.

#### Scenario: Run of ten
- **WHEN** the user starts a run for LYRICAL and at least ten unrated candidates exist
- **THEN** ten songs are asked about, and how many are left is shown

#### Scenario: Few left
- **WHEN** only four unrated candidates exist
- **THEN** the run has four songs

#### Scenario: Model updated during the run
- **WHEN** a background update finishes after the third answer
- **THEN** the remaining songs are the same as before

### Requirement: Yes, Partly, No
The screen MUST offer Yes, Partly and No in that order from left to right, on the keys 1, 2 and 3. Each answer MUST be saved at once and move to the next song. The user MUST be able to skip a song without rating it.

#### Scenario: Partly by key
- **WHEN** the user presses 2
- **THEN** the song is saved as partly the tag and the next song starts

#### Scenario: Skip
- **WHEN** the user skips a song
- **THEN** it stays unrated and the next song starts

#### Scenario: Stopping early
- **WHEN** the user leaves after four answers
- **THEN** those four ratings are kept

### Requirement: Undo the last answer
The user MUST be able to undo their answers one by one, back to the start of the run. Undoing MUST withdraw the rating and return to that song.

#### Scenario: Wrong key
- **WHEN** the user presses 3 by mistake and then Z
- **THEN** the No is withdrawn and the same song is asked about again
