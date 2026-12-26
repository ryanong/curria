## MODIFIED Requirements

### Requirement: One home library per Curria library
A Curria library MUST have at most one home library, chosen by the user and stored in the Curria database. The home MUST be one of the supported home kinds, identified by its kind and location. Curria MUST NOT write to any library other than the chosen home. Besides the home, Curria MUST read only the watched folders the user has added.

#### Scenario: Choosing a home
- **WHEN** the user chooses a Rekordbox home at the default Rekordbox location
- **THEN** the home kind and location are stored, and later syncs read from that Rekordbox library

#### Scenario: Sync without a home
- **WHEN** sync is run with no home chosen and no watched folder
- **THEN** sync fails with an error telling the user to add a home library or a folder first, and the catalog is unchanged

#### Scenario: Sync with only folders
- **WHEN** sync is run with no home chosen and one watched folder
- **THEN** the folder's songs are read into the catalog

#### Scenario: Changing the home
- **WHEN** the user chooses a different home than the stored one
- **THEN** the new home replaces the old one, and the next sync re-resolves every track against the new home

## ADDED Requirements

### Requirement: Watched folders
The user MUST be able to add and remove watched folders. Each sync MUST read every audio file under each watched folder, with metadata from the file's tags, in the same transaction as the home. A watched-folder track's identity MUST be its absolute normalized path. A file whose path the home already holds MUST NOT be read again from a folder. Files gone from a folder, and a removed folder's songs, MUST be marked absent.

#### Scenario: New folder read
- **WHEN** the user adds `~/Music/Bandcamp` holding 48 audio files and sync runs
- **THEN** 48 songs are in the catalog and can be searched and tagged

#### Scenario: File already in the home
- **WHEN** a watched folder holds a file the playlist-file home also lists
- **THEN** the catalog has one song for that file

#### Scenario: Folder removed
- **WHEN** the user removes a watched folder and sync runs
- **THEN** its songs are marked absent, keeping their labels

### Requirement: Unreadable watched folder kept
A watched folder that cannot be read at all MUST be skipped, its songs left as they were, and the sync report MUST name it as not found.

#### Scenario: Drive unplugged
- **WHEN** a watched folder's drive is not connected and sync runs
- **THEN** the folder's songs are unchanged and the report says the folder was not found

### Requirement: Watched-folder songs are never written to the home
A playlist written to the home MUST leave out watched-folder songs that the home does not hold, and report each one left out. A watched-folder song's file genre MUST be writable when approved, as for home songs.

#### Scenario: Set with a folder song
- **WHEN** a set of 12 songs, one from a watched folder only, is sent to Rekordbox
- **THEN** the playlist has the other 11 in order, and the report names the one left out
