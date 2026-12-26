# Spec Delta

## MODIFIED Requirements

### Requirement: Curria never manages audio files
Curria MUST NOT create, move, rename, copy or delete audio files in the home. Every write to the home MUST be one of the narrow playlist writes defined by the home adapter contract, a rewrite of an audio file's genre tag as defined by genre tags, or setting the BPM of a song that has none, once approved. A genre rewrite MUST change no other tag and no audio data. A BPM write MUST change only the BPM.

#### Scenario: Approving a track into a playlist
- **WHEN** a track is added to a playlist through Curria
- **THEN** only the playlist's membership changes, and the audio file and its location are untouched

#### Scenario: Genre rewrite
- **WHEN** a song gains a tag and its file's genre tag is rewritten
- **THEN** the file keeps its path, name, audio and every other tag

#### Scenario: BPM write
- **WHEN** an approved BPM is written to a song
- **THEN** the song keeps its path, name, audio, genre and every other field

## ADDED Requirements

### Requirement: Measured BPM written to the home on approval
A client MUST be able to queue, for each song whose measured tempo is sure and that has no BPM in the home, a change that gives the song that BPM. Queuing MUST NOT write anything. Approving MUST set the BPM in the home, as a whole number, only if the song still has no BPM there; a song that has gained one MUST be left alone and reported. The Apple Music home MUST support this write. Other home kinds MUST report it as unsupported.

#### Scenario: Approved
- **WHEN** a change giving Train 84 BPM is approved and Train has no BPM in Music
- **THEN** Train has 84 BPM in Music

#### Scenario: Song gained a BPM meanwhile
- **WHEN** a change giving Train 84 BPM is approved but Train now has 85 BPM in Music
- **THEN** Train keeps 85 and the change is reported as not written

#### Scenario: Unsupported home
- **WHEN** the home is a Traktor collection
- **THEN** no BPM change is queued and the user is told the home cannot take BPMs
