# sources-screen Specification

## Purpose

The Sources screen: bring curria up to date with one button, and control what it reads from and writes to the user's own music library.

## Requirements

### Requirement: One update does everything
The screen MUST offer a single update that reads the home library, listens to new songs, learns from the user's tags and suggests tags, in that order, skipping what has nothing to do. It MUST show each step, what it did and when. The user MUST be able to keep working and to stop it, and work already finished MUST be kept.

#### Scenario: New songs in the home
- **WHEN** twelve songs were added in the DJ app and the user updates
- **THEN** the twelve songs are in curria, can be searched, and have suggested tags

#### Scenario: Nothing to do
- **WHEN** nothing has changed since the last update
- **THEN** the screen says everything is up to date

#### Scenario: Stopped and continued
- **WHEN** the user stops an update after 30 of 80 new songs and updates again later
- **THEN** the second update listens to the remaining 50

### Requirement: Choose the home library
When no home library is chosen, the screen MUST say so and let the user choose one. Everything that does not need a home MUST still work.

#### Scenario: No home yet
- **WHEN** the user opens Sources with no home chosen
- **THEN** they can choose a Rekordbox library or a folder of playlists, and can still update the songs already in curria

### Requirement: Playlists that teach
The screen MUST list the playlists that teach a tag, with the tag, and let the user add and remove them. Where the tag already has songs, the user MUST be told what will happen to them before it is done.

#### Scenario: Add a teaching playlist
- **WHEN** the user chooses a home playlist to teach STILL
- **THEN** it is listed as teaching STILL
