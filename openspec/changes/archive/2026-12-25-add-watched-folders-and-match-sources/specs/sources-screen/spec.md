## ADDED Requirements

### Requirement: Watched folders on Sources
Under the home library, the screen MUST list each watched folder with its song count and whether it was read, and MUST let the user add a folder and remove one. Adding a folder MUST start an update.

#### Scenario: Add a folder
- **WHEN** the user chooses Add a source and picks `~/Downloads/Promos`
- **THEN** it is listed under Also watching, an update starts, and the folder shows 9 songs when it finishes

#### Scenario: Folder not found
- **WHEN** the last update could not read a watched folder
- **THEN** the folder is listed as not found

### Requirement: Home library details when idle
When no update is running and no change waits for approval, the screen's side panel MUST show the home library's location, when it was last read, what that read found, how many songs wait to be written back and anything blocking writes, with actions to update, review the new songs, change the home library and import again. While an update runs or changes wait, the panel MUST show the update steps and the changes waiting.

#### Scenario: Idle
- **WHEN** the user opens Sources with nothing running and nothing waiting
- **THEN** the panel shows the home library's details and Update now

#### Scenario: Changes waiting
- **WHEN** a playlist from a set waits for approval
- **THEN** the panel lists it under Waiting for your OK

## MODIFIED Requirements

### Requirement: Playlists that teach
The screen MUST list the playlists that teach a tag, with the tag, how many songs each has and how many joined since the last read, and let the user add and remove them. Where the tag already has songs, the user MUST be told what will happen to them before it is done.

#### Scenario: Add a teaching playlist
- **WHEN** the user chooses a home playlist to teach STILL
- **THEN** it is listed as teaching STILL with its song count

#### Scenario: Songs added in the DJ app
- **WHEN** three songs were added to the Flowing playlist since the last read
- **THEN** its row says 3 added since last read
