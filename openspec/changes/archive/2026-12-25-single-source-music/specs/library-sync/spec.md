# Spec Delta

## MODIFIED Requirements

### Requirement: One home library per Curria library
A Curria library MUST have at most one home library, chosen by the user and stored in the Curria database. The home MUST be one of the supported home kinds, identified by its kind and location. Curria MUST read songs only from the home and MUST NOT write to any library other than the home.

#### Scenario: Choosing a home
- **WHEN** the user chooses a Rekordbox home at the default Rekordbox location
- **THEN** the home kind and location are stored, and later syncs read from that Rekordbox library

#### Scenario: Sync without a home
- **WHEN** sync is run with no home chosen
- **THEN** sync fails with an error telling the user to choose a home library first, and the catalog is unchanged

#### Scenario: Sync with only folders
- **WHEN** a library that only watched folders, with no home, is opened and synced
- **THEN** sync asks the user to choose a home library, and the folder songs stay in the catalog, hidden, with their tags

#### Scenario: Changing the home
- **WHEN** the user chooses a different home than the stored one
- **THEN** the new home replaces the old one, the next sync re-resolves every track against the new home, and songs it does not hold are hidden

### Requirement: Sync reflects removals from the home
A track that a sync no longer finds in the home MUST be hidden rather than deleted, keeping its tags, set places, sound tags and current analysis and listening results. Hidden tracks MUST be excluded from lists, training, classification, search and write targets, and MUST NOT be analyzed or listened to. A track that reappears in the home, under its old identity or matched as the same song, MUST be shown again with what it kept.

#### Scenario: Track removed from the home
- **WHEN** a track is deleted from the home's collection and sync runs
- **THEN** the track is hidden and no longer appears in lists or search results

#### Scenario: Track restored
- **WHEN** a hidden track is added back to the home and sync runs
- **THEN** it is shown with its earlier embeddings and labels intact

## ADDED Requirements

### Requirement: Same song recognised under a new identity
After a sync, each new home track MUST be compared with hidden tracks. They are the same song when their fingerprints match over at least 90% of the shorter song, their lengths differ by at most 2 seconds, and their listening likeness is at least 0.99. The hidden track MUST then take the new track's identity and be shown with what it kept, and the new track MUST be dropped. A fingerprint match that fails another test MUST NOT be matched and MUST be reported as unclear.

#### Scenario: Folder song imported into Music
- **WHEN** a hidden song from a removed folder is imported into Music, re-encoded at a lower bitrate, and sync runs
- **THEN** the song is shown as a Music track with its personal tags and set places

#### Scenario: Instrumental is not the vocal version
- **WHEN** a hidden vocal version and a new instrumental version match by fingerprint but their listening likeness is 0.95
- **THEN** they are not matched, and the pair is reported as unclear

#### Scenario: Edit is not the extended mix
- **WHEN** a hidden extended mix and a new radio edit differ in length by 90 seconds
- **THEN** they are not matched

### Requirement: Copies of the same song paired one to one
Where several hidden tracks and several new home tracks are all the same song, each hidden track MUST be matched to at most one new track. They MUST be paired by file name first, then in any order, as many as pair up; the rest MUST stay as they are.

#### Scenario: Two copies each side
- **WHEN** two hidden copies and two new Music copies of a song match
- **THEN** each hidden copy takes one Music copy, and none is left over

#### Scenario: More copies in Music
- **WHEN** one hidden copy and two new Music copies match
- **THEN** the hidden copy takes one, and the other stays a new song

### Requirement: Stale results of hidden songs cleaned up
At startup, the app MUST start a background job that deletes the analysis, intensity and listening results of hidden tracks that are at an older version than the current one. The job MUST NOT touch shown tracks, tags, set places or sound tags, and MUST NOT hold up the app.

#### Scenario: Analysis version raised
- **WHEN** the analysis version has gone up and a hidden track has features at the old version
- **THEN** after startup its features and intensity are deleted, and its tags remain

#### Scenario: Results still current
- **WHEN** a hidden track's embeddings are at the current listening version
- **THEN** the job keeps them

## REMOVED Requirements

### Requirement: Watched folders
**Reason**: Music is the single source of truth; songs are imported into Music instead of read from folders.
**Migration**: Import the folders into Music, then update; folder songs are matched to their Music tracks and keep their tags and sets.

### Requirement: Unreadable watched folder kept
**Reason**: Watched folders are removed.
**Migration**: None.

### Requirement: Watched-folder songs are never written to the home
**Reason**: Watched folders are removed; every shown song is in the home.
**Migration**: None.
