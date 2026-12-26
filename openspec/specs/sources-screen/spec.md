# sources-screen Specification

## Purpose

The Sources screen: bring curria up to date with one button, and control what it reads from and writes to the user's own music library.

## Requirements

### Requirement: One update does everything
The screen MUST offer a single update that reads the home library, listens to new songs, learns from the user's tags and suggests tags, in that order, skipping what has nothing to do. It MUST show each step, what it did and when. The update MUST NOT write to the home library. The user MUST be able to keep working and to stop it, and work already finished MUST be kept.

#### Scenario: New songs in the home
- **WHEN** twelve songs were added in the DJ app and the user updates
- **THEN** the twelve songs are in curria, can be searched, and have suggested tags

#### Scenario: Nothing to do
- **WHEN** nothing has changed since the last update
- **THEN** the screen says everything is up to date

#### Scenario: Stopped and continued
- **WHEN** the user stops an update after 30 of 80 new songs and updates again later
- **THEN** the second update listens to the remaining 50

#### Scenario: Genre changes found
- **WHEN** an update finds three songs whose genre in the home differs from their files
- **THEN** the home is unchanged and the three songs are listed as waiting

### Requirement: Choose the home library
When no home library is chosen, the screen MUST say so and let the user choose one. When one is chosen, the screen MUST offer to change it, listing the same choices. Everything that does not need a home MUST still work.

#### Scenario: No home yet
- **WHEN** the user opens Sources with no home chosen
- **THEN** they can choose a Rekordbox library, a Traktor collection or a folder of playlists, and can still update the songs already in curria

#### Scenario: Apple Music on a Mac
- **WHEN** the user opens Sources with no home chosen, on a Mac where a Music library is found
- **THEN** they can also choose Apple Music

#### Scenario: No Apple Music elsewhere
- **WHEN** the user opens Sources with no home chosen, on a computer that is not a Mac
- **THEN** Apple Music is not offered

#### Scenario: Change the home
- **WHEN** the home is a folder of playlists and the user chooses Change home library, then Apple Music
- **THEN** Apple Music is the home, and the next update reads it

### Requirement: Playlists that teach
The screen MUST list the playlists that teach a tag, with the tag, how many songs each has and how many joined since the last read, and let the user add and remove them. Where the tag already has songs, the user MUST be told what will happen to them before it is done.

#### Scenario: Add a teaching playlist
- **WHEN** the user chooses a home playlist to teach STILL
- **THEN** it is listed as teaching STILL with its song count

#### Scenario: Songs added in the DJ app
- **WHEN** three songs were added to the Flowing playlist since the last read
- **THEN** its row says 3 added since last read

### Requirement: Changes waiting for the home
The screen MUST list every change waiting to be written to the home library, each with what it does, and let the user skip any of them and write the rest with one action. A playlist sent from a set MUST name the songs left out. Writing MUST be refused with a reason while the DJ app is open.

#### Scenario: Skip one, write the rest
- **WHEN** a new playlist and genre changes on three songs are waiting, and the user skips the playlist and writes
- **THEN** only the genre changes are written, and the playlist is no longer waiting

#### Scenario: DJ app open
- **WHEN** Rekordbox is running and the user writes
- **THEN** nothing is written and the screen asks to close Rekordbox

### Requirement: Songs that could not be read
The screen MUST list songs the last update could not read, with the reason for each.

#### Scenario: Missing file
- **WHEN** a song's file was moved away
- **THEN** it is listed as missing, and the rest of the update finished

### Requirement: First launch
With no songs and no home library, Library MUST offer to bring in music from Rekordbox, Traktor or a folder, saying which DJ apps were found, and choosing one MUST start reading it and then the import review.

#### Scenario: Rekordbox found
- **WHEN** the user opens curria for the first time with Rekordbox installed and chooses it
- **THEN** curria reads its library and then offers the import review

### Requirement: What the last read found
The home library's card MUST show how many songs the last read added, changed and removed.

#### Scenario: After a read
- **WHEN** the last read found 12 new songs, 3 changed and 1 removed
- **THEN** the card shows New songs 12, Tags changed 3, Removed 1

### Requirement: An update shows how long it has left
While an update runs, its progress MUST show roughly how much time the current step has left, worked out from how fast that step has gone so far, and MUST revise it as the step goes on. It MUST NOT show a time before the step has made enough progress to judge.

#### Scenario: Partway through listening
- **WHEN** the listening step has taken two minutes to do a quarter of its songs
- **THEN** the progress says about six minutes are left

#### Scenario: Just started
- **WHEN** a step has only just begun
- **THEN** no time left is shown

### Requirement: Home library details when idle
When no update is running and no change waits for approval, the screen's side panel MUST show the home library's location, when it was last read, what that read found, how many songs wait to be written back and anything blocking writes, with actions to update, review the new songs, change the home library and import again. While an update runs or changes wait, the panel MUST show the update steps and the changes waiting.

#### Scenario: Idle
- **WHEN** the user opens Sources with nothing running and nothing waiting
- **THEN** the panel shows the home library's details and Update now

#### Scenario: Changes waiting
- **WHEN** a playlist from a set waits for approval
- **THEN** the panel lists it under Waiting for your OK
