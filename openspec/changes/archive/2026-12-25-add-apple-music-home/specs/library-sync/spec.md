# Spec Delta

## ADDED Requirements

### Requirement: Apple Music home
On a Mac, an Apple Music home MUST read the user's live Music library, with no export or path to choose. Writes MUST be limited to adding a track to a playlist, creating playlists and playlist folders, and setting a track's genre or missing BPM once approved. Curria MUST NOT change any other Music data. Each track MUST be identified by its Music persistent ID.

#### Scenario: Apple Music playlists read
- **WHEN** sync runs against an Apple Music home
- **THEN** the playlist tree matches Music's, including folders and smart playlists, and each track carries its persistent ID

#### Scenario: Purchased song read
- **WHEN** the library holds a downloaded iTunes Store purchase stored as an `.m4a` file
- **THEN** sync adds it to the catalog at that file's path

#### Scenario: Add to an existing Apple Music playlist
- **WHEN** a track is added to the user's Music playlist `Sunday Waves` while writes are ready
- **THEN** the track appears at the end of `Sunday Waves` in Music, and no other playlist or track has changed

#### Scenario: Create an Apple Music playlist in a folder
- **WHEN** a playlist `Friday` is created in the Music folder `Sets`
- **THEN** `Sets` holds an empty playlist `Friday` in Music

#### Scenario: Not on a Mac
- **WHEN** the user chooses an Apple Music home on a computer that is not a Mac
- **THEN** the choice is refused with a reason saying Apple Music homes need macOS, and the stored home is unchanged

### Requirement: Apple Music built-in playlists hidden
Playlists that Music makes itself, such as Library, Music, Purchased and Downloaded, MUST NOT appear in the playlist tree, so they can be neither trained on nor written to.

#### Scenario: Built-in playlist
- **WHEN** an Apple Music home is read
- **THEN** no playlist in the tree is Music's own Library, Music or Purchased playlist

### Requirement: Apple Music writes need permission to control Music
Write readiness for an Apple Music home MUST report blocked, with the reason "Allow Curria to control Music in System Settings", while macOS denies Curria control of Music. Reading the library MUST NOT need that permission.

#### Scenario: Permission denied
- **WHEN** a write to an Apple Music home is requested and macOS denies Curria control of Music
- **THEN** write readiness reports blocked with that reason, and the write is refused

#### Scenario: Read without permission
- **WHEN** sync runs against an Apple Music home while macOS denies Curria control of Music
- **THEN** the library is read as usual

### Requirement: Undownloaded purchases explained
A track Music lists without a local file MUST be skipped as cloud-only. For an Apple Music home, the report MUST tell the user to download it in Music to include it.

#### Scenario: Purchase still in iCloud
- **WHEN** an iTunes Store purchase is in the library but not downloaded
- **THEN** it is not added to the catalog, it is counted as cloud-only, and the user is told to download it in Music

### Requirement: Protected files skipped
A track whose local file is copy-protected (DRM) MUST be skipped and reported as protected, not as damaged or missing, whatever the home kind.

#### Scenario: Old protected purchase
- **WHEN** the home lists a track whose file is a DRM-protected `.m4p`
- **THEN** it is not added to the catalog and the report lists it as protected

## MODIFIED Requirements

### Requirement: Home backed up before writes
Before the first write of a write batch, the adapter MUST back up the home's library database or file, unless the home kind's writes only touch the playlist files being edited. A home whose library cannot be copied safely, such as Apple Music, MUST instead keep a timestamped copy of the membership of every existing playlist before its first change in the batch. Writes MUST NOT proceed if the backup fails.

#### Scenario: Rekordbox backup
- **WHEN** a batch of writes to a Rekordbox home begins
- **THEN** a timestamped copy of `master.db` is written before the first change

#### Scenario: Apple Music playlist backup
- **WHEN** a track is added to the existing Music playlist `Sunday Waves`
- **THEN** before the change, a timestamped file listing the persistent IDs of `Sunday Waves`'s tracks, in order, is written to Curria's backups

#### Scenario: Backup failure
- **WHEN** the backup cannot be written
- **THEN** no write is made and the error names the backup location

### Requirement: Home genre matched to the file on approval
After reading genres from audio files, sync MUST queue each song whose genre in the home's own library differs from its file as a change waiting for approval, and MUST NOT write it. Once approved, the genre MUST be written as the track's genre in Rekordbox or Apple Music, or as the `GENRE` attribute of the track's entry in a Traktor collection. Nothing else in the home MUST change. These writes MUST follow the home's write readiness and backup rules.

#### Scenario: Waiting after sync
- **WHEN** a file's genre is `House; FLOWING`, Rekordbox lists `House`, and sync runs
- **THEN** Rekordbox still lists `House`, and a genre change for the track waits for approval

#### Scenario: Rekordbox closed
- **WHEN** that change is approved with Rekordbox closed
- **THEN** after a backup, Rekordbox lists the track's genre as `House; FLOWING`

#### Scenario: Traktor entry
- **WHEN** a genre change for a Traktor entry is approved with Traktor closed
- **THEN** the entry's `GENRE` matches the file, and every other byte of the collection is unchanged

#### Scenario: Apple Music track
- **WHEN** a genre change for an Apple Music track is approved while writes are ready
- **THEN** Music lists the track's genre as the file's, and no other field of the track has changed

#### Scenario: DJ app open
- **WHEN** a genre change is approved while Rekordbox is running
- **THEN** no genre is written to Rekordbox, and the user is told to close Rekordbox
