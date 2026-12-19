## MODIFIED Requirements

### Requirement: Curria never manages audio files
Curria MUST NOT create, move, rename, copy or delete audio files in the home. Every write to the home MUST be one of the narrow playlist writes defined by the home adapter contract, or a rewrite of an audio file's genre tag as defined by genre tags. A genre rewrite MUST change no other tag and no audio data.

#### Scenario: Approving a track into a playlist
- **WHEN** a track is added to a playlist through Curria
- **THEN** only the playlist's membership changes, and the audio file and its location are untouched

#### Scenario: Genre rewrite
- **WHEN** a song gains a tag and its file's genre tag is rewritten
- **THEN** the file keeps its path, name, audio and every other tag

## ADDED Requirements

### Requirement: Genre read from the audio file
On sync, a track's genre MUST be read from its audio file's genre tag, whatever the home kind. The home's own genre value MUST be used only when the file has no genre tag or cannot be read.

#### Scenario: Rekordbox holds an older genre
- **WHEN** a Rekordbox home lists a track's genre as `House` and its file's genre tag is `House; FLOWING`
- **THEN** the track's genre is stored as `House; FLOWING`

### Requirement: Home genre matched to the file on sync
After reading genres from audio files, sync MUST write each genre that differs into the home's own library: the track's genre in Rekordbox, or the `GENRE` attribute of the track's entry in a Traktor collection. Nothing else in the home MUST change. These writes MUST follow the home's write readiness and backup rules. While the home is blocked, sync MUST still complete and tell the user how to unblock genre updates.

#### Scenario: Rekordbox closed
- **WHEN** a file's genre is `House; FLOWING`, Rekordbox lists `House`, and sync runs with Rekordbox closed
- **THEN** after a backup, Rekordbox lists the track's genre as `House; FLOWING`

#### Scenario: Traktor entry
- **WHEN** a file's genre differs from its Traktor entry's `GENRE` and sync runs with Traktor closed
- **THEN** the entry's `GENRE` matches the file, and every other byte of the collection is unchanged

#### Scenario: DJ app open
- **WHEN** sync runs while Rekordbox is running
- **THEN** the catalog syncs, no genre is written to Rekordbox, and the user is told to close Rekordbox to update genres there
