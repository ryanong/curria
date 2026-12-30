# Spec Delta

## MODIFIED Requirements

### Requirement: Curria never manages audio files
Curria MUST NOT create, move, rename, copy or delete audio files in the home. Every write to the home MUST be one of the narrow playlist writes defined by the home adapter contract, a rewrite of an audio file's genre tag as defined by genre tags, or setting the BPM of a song that has none or still has the one curria wrote, once approved. A genre rewrite MUST change no other tag and no audio data. A BPM write MUST change only the BPM.

#### Scenario: Approving a track into a playlist
- **WHEN** a track is added to a playlist through Curria
- **THEN** only the playlist's membership changes, and the audio file and its location are untouched

#### Scenario: Genre rewrite
- **WHEN** a song gains a tag and its file's genre tag is rewritten
- **THEN** the file keeps its path, name, audio and every other tag

#### Scenario: BPM write
- **WHEN** an approved BPM is written to a song
- **THEN** the song keeps its path, name, audio, genre and every other field

### Requirement: Measured BPM written to the home on approval
A client MUST be able to queue, for each song that has no BPM in the home and has a tempo the user set or a measured one, a change that gives the song that BPM, the user's first. Sure tempos and estimates MUST be queued separately. Queuing MUST NOT write anything. Approving MUST set the BPM in the home, as a whole number, only if the song still has no BPM there, or for a correction still has the one curria wrote; a song that has gained another MUST be left alone and reported. The Apple Music home MUST support this write. Other home kinds MUST report it as unsupported.

#### Scenario: Approved
- **WHEN** a change giving Train 84 BPM is approved and Train has no BPM in Music
- **THEN** Train has 84 BPM in Music

#### Scenario: Song gained a BPM meanwhile
- **WHEN** a change giving Train 84 BPM is approved but Train now has 85 BPM in Music
- **THEN** Train keeps 85 and the change is reported as not written

#### Scenario: Unsupported home
- **WHEN** the home is a Traktor collection
- **THEN** no BPM change is queued and the user is told the home cannot take BPMs

### Requirement: Apple Music home
On a Mac, an Apple Music home MUST read the user's live Music library, with no export or path to choose. Writes MUST be limited to adding a track to a playlist, creating playlists and playlist folders, and setting a track's genre, its missing BPM or a BPM curria wrote, once approved. Curria MUST NOT change any other Music data. Each track MUST be identified by its Music persistent ID.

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

## ADDED Requirements

### Requirement: A BPM curria wrote can be corrected
When the user sets a tempo for a song whose BPM in the home is still the one curria wrote, a client MUST be able to queue a change that replaces it. A BPM curria did not write MUST NOT be replaced.

#### Scenario: Wrong estimate corrected
- **WHEN** curria wrote 126 to a song, the user sets it to 63, and the change is queued and approved
- **THEN** the song has 63 BPM in Music

#### Scenario: BPM came with the song
- **WHEN** a song's file always said 140 and the user sets it to 70
- **THEN** no change is queued and the song keeps 140 in Music

#### Scenario: Edited in Music since
- **WHEN** curria wrote 126, the user sets 63 in curria, and the song has 64 in Music when the change is approved
- **THEN** the song keeps 64 and the change is reported as not written
