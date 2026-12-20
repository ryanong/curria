## ADDED Requirements

### Requirement: Where the user is in the import
Each step of the import MUST show the three steps, which one is open, and which are done.

#### Scenario: Second step
- **WHEN** the user is choosing what to do with genres
- **THEN** "Crates or sets" is marked done and "Genres" is marked open, step 2 of 3

### Requirement: Find a playlist
The playlists step MUST let the user narrow the list by name and by folder.

#### Scenario: Filter
- **WHEN** the user types "deep"
- **THEN** only playlists whose names hold "deep" are listed, and choices already made are kept

### Requirement: Say what finishing makes
The last step's button MUST say how many trained tags, sets and sound tags finishing will make.

#### Scenario: Finish
- **WHEN** the user chose 9 playlists or genres to train, 4 sets and 2 sounds
- **THEN** the button reads "Finish: 9 train tags, 4 sets, 2 sound tags"
