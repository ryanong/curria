## MODIFIED Requirements

### Requirement: Curria never manages audio files
Curria MUST NOT create, move, rename, copy or delete audio files in the home. Every write to the home MUST be one of the narrow playlist writes defined by the home adapter contract, or a rewrite of an audio file's genre tag as defined by genre tags. A genre rewrite MUST change no other tag and no audio data.

#### Scenario: Approving a track into a playlist
- **WHEN** a track is added to a playlist through Curria
- **THEN** only the playlist's membership changes, and the audio file and its location are untouched

#### Scenario: Genre rewrite
- **WHEN** a song gains a tag and its file's genre tag is rewritten
- **THEN** the file keeps its path, name, audio and every other tag

### Requirement: Rekordbox home
A Rekordbox home MUST read and write the Rekordbox 6/7 `master.db` through the `rbox` crate at a pinned version. Writes MUST be limited to adding a track to a playlist, creating playlists and playlist folders, and setting a track's genre once approved. Curria MUST NOT modify any other part of Rekordbox tracks, nor cue points, beat grids, My Tags or analysis files. Writes MUST be refused while Rekordbox is running.

#### Scenario: Rekordbox playlists read
- **WHEN** sync runs against a Rekordbox home
- **THEN** the playlist tree matches Rekordbox's, including folders and smart playlists, and tracks carry their Rekordbox content IDs

#### Scenario: Add to a Rekordbox playlist
- **WHEN** a track is added to a Rekordbox playlist with Rekordbox closed
- **THEN** after reopening Rekordbox, the track appears at the end of that playlist and no other Rekordbox data has changed

## ADDED Requirements

### Requirement: Genre read from the audio file
On sync, a track's genre MUST be read from its audio file's genre tag, whatever the home kind. The home's own genre value MUST be used only when the file has no genre tag or cannot be read.

#### Scenario: Rekordbox holds an older genre
- **WHEN** a Rekordbox home lists a track's genre as `House` and its file's genre tag is `House; FLOWING`
- **THEN** the track's genre is stored as `House; FLOWING`

### Requirement: Home genre matched to the file on approval
After reading genres from audio files, sync MUST queue each song whose genre in the home's own library differs from its file as a change waiting for approval, and MUST NOT write it. Once approved, the genre MUST be written as the track's genre in Rekordbox, or as the `GENRE` attribute of the track's entry in a Traktor collection. Nothing else in the home MUST change. These writes MUST follow the home's write readiness and backup rules.

#### Scenario: Waiting after sync
- **WHEN** a file's genre is `House; FLOWING`, Rekordbox lists `House`, and sync runs
- **THEN** Rekordbox still lists `House`, and a genre change for the track waits for approval

#### Scenario: Rekordbox closed
- **WHEN** that change is approved with Rekordbox closed
- **THEN** after a backup, Rekordbox lists the track's genre as `House; FLOWING`

#### Scenario: Traktor entry
- **WHEN** a genre change for a Traktor entry is approved with Traktor closed
- **THEN** the entry's `GENRE` matches the file, and every other byte of the collection is unchanged

#### Scenario: DJ app open
- **WHEN** a genre change is approved while Rekordbox is running
- **THEN** no genre is written to Rekordbox, and the user is told to close Rekordbox
