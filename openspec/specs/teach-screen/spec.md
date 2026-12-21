# teach-screen Specification

## Purpose

Teach curria one tag quickly: hear a short run of chosen songs and answer Yes, Partly or No, without leaving the keyboard.

## Requirements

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
The screen MUST offer Yes, Partly and No in that order from left to right, on the keys 1, 2 and 3. Each answer MUST be saved at once and move to the next song without an answer: those further on first, then those left behind. Skipped songs MUST NOT come up again by themselves. The user MUST be able to skip a song without rating it.

#### Scenario: Partly by key
- **WHEN** the user presses 2
- **THEN** the song is saved as partly the tag and the next song starts

#### Scenario: Skip
- **WHEN** the user skips a song
- **THEN** it stays unrated and the next song starts

#### Scenario: Stopping early
- **WHEN** the user leaves after four answers
- **THEN** those four ratings are kept

### Requirement: Return to any song
The user MUST be able to go to any playable song of the run, by keyboard or by clicking it, including after the last answer. The songs MUST be listed in the order of the run with their answers, and MUST NOT move in that list during the run. Going to a song MUST keep its answer. The user MUST be able to replace that answer, or to clear it, which withdraws the rating and leaves the song to be asked about.

#### Scenario: Wrong key
- **WHEN** the user presses 3 by mistake, goes back to that song and presses 1
- **THEN** the song is saved as Yes and the next song without an answer comes up

#### Scenario: List keeps its order
- **WHEN** the user goes back to the first song and answers it again
- **THEN** every song is at the same place in the list as before

#### Scenario: Earlier answer cleared
- **WHEN** the user goes back to a song answered several songs ago and presses Z
- **THEN** its rating is withdrawn, the same song stays up, and the other answers are kept

#### Scenario: Song left behind
- **WHEN** the user moves past a song without answering or skipping it, and answers the rest
- **THEN** that song comes up before the run ends

### Requirement: Teach from a tag's own screen
A personal tag's screen MUST offer Teach mode, which opens the teach screen for that tag with its least sure songs first.

#### Scenario: Teach mode
- **WHEN** the user presses Teach mode on FLOWING
- **THEN** the teach screen opens on FLOWING with the song curria is least sure of
