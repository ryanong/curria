# Spec Delta

## ADDED Requirements

### Requirement: Traktor home
A Traktor home MUST read and write Traktor's `collection.nml`. Writes MUST be limited to adding a track to a playlist and creating playlists and playlist folders. Curria MUST NOT change the collection's track entries, cue points, beat grids or any other part of the file outside the playlist tree, which MUST survive a write byte for byte. Genre writes during sync, defined separately, are the only exception.

#### Scenario: Traktor playlists read
- **WHEN** sync runs against a Traktor home
- **THEN** the playlist tree matches Traktor's, including folders and smart playlists, and each track is identified by its Traktor location key

#### Scenario: Add to a Traktor playlist
- **WHEN** a track is added to a Traktor playlist with Traktor closed
- **THEN** after reopening Traktor, the track appears at the end of that playlist, and every byte of the collection outside the playlist tree is unchanged

#### Scenario: Create a Traktor playlist in a folder
- **WHEN** a playlist `Friday` is created in the Traktor folder `Sets`
- **THEN** after reopening Traktor, `Sets` holds an empty playlist `Friday`

### Requirement: Traktor writes refused while it runs
Writes to a Traktor home MUST be refused while Traktor is running, because Traktor overwrites its collection when it quits.

#### Scenario: Traktor open
- **WHEN** a write to a Traktor home is requested while Traktor is running
- **THEN** write readiness reports blocked with the reason "Close Traktor", and the write is refused

### Requirement: Traktor collection backed up and replaced whole
Before the first write of a batch, a timestamped copy of `collection.nml` MUST be kept. Each write MUST replace the collection whole, so that an interrupted write leaves either the old or the new collection, never a partial file.

#### Scenario: Traktor backup
- **WHEN** a batch of writes to a Traktor home begins
- **THEN** a timestamped copy of `collection.nml` is written before the first change

#### Scenario: Interrupted write
- **WHEN** writing the new collection fails partway
- **THEN** `collection.nml` still holds the collection as it was before the write

### Requirement: Installed Traktor collection found
Choosing the installed Traktor MUST use the `collection.nml` in the newest Traktor version folder. The user MUST also be able to choose a collection at any path.

#### Scenario: Several Traktor versions installed
- **WHEN** both `Traktor 3.10.0` and `Traktor 3.11.1` folders hold a `collection.nml` and the user chooses the installed Traktor
- **THEN** the home is the `Traktor 3.11.1` collection

#### Scenario: No Traktor installed
- **WHEN** the user chooses the installed Traktor and no Traktor collection exists
- **THEN** choosing fails with an error saying no Traktor collection was found, and the stored home is unchanged
