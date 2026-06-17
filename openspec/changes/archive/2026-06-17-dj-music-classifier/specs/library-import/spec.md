## ADDED Requirements

### Requirement: Rekordbox XML import
The system MUST parse a Rekordbox XML library export file and extract track metadata into the normalized `TrackMetadata` schema. Missing fields MUST be treated as `None` without failing.

#### Scenario: Successful Rekordbox import
- **WHEN** `curria import --rekordbox /path/to/rekordbox.xml` is run
- **THEN** all tracks in the export are added to the database with available metadata (title, artist, genre, BPM, key, rating, custom tags, color label, play count, file path)

#### Scenario: Tolerant parsing of missing fields
- **WHEN** a Rekordbox XML track entry is missing optional fields (e.g., BPM, key)
- **THEN** those fields are stored as `NULL` in the database and import continues without error

### Requirement: Traktor NML import
The system MUST parse a Traktor `collection.nml` file and extract track metadata into the normalized schema.

#### Scenario: Successful Traktor import
- **WHEN** `curria import --traktor /path/to/collection.nml` is run
- **THEN** all tracks are added to the database with available metadata

### Requirement: iTunes XML import
The system MUST parse an iTunes library XML file and extract track metadata into the normalized schema.

#### Scenario: Successful iTunes import
- **WHEN** `curria import --itunes "/path/to/iTunes Music Library.xml"` is run
- **THEN** all tracks are added to the database with available metadata

### Requirement: Raw ID3 directory scan
The system MUST scan a directory recursively, reading ID3 tags from all supported audio files, as a fallback import method.

#### Scenario: Directory scan import
- **WHEN** `curria import --scan /path/to/music` is run
- **THEN** all audio files in the directory tree are scanned, ID3 metadata is extracted, and tracks are added to the database

### Requirement: Normalized TrackMetadata schema
All import sources MUST produce a unified `TrackMetadata` struct with the following fields: `path` (required), `title`, `artist`, `album`, `genre`, `bpm`, `key`, `rating`, `custom_tags`, `duration_secs`, `color_label`, `play_count`. All fields except `path` MUST be optional.

#### Scenario: Cross-source consistency
- **WHEN** the same track is present in both a Rekordbox export and via ID3 scan
- **THEN** the Rekordbox metadata takes precedence (richer source wins on conflict)

### Requirement: Upsert on re-import
Re-importing a library source MUST update existing track metadata without creating duplicate database records. Track identity SHALL be determined by normalized file path.

#### Scenario: Re-import updates metadata
- **WHEN** `curria import` is run a second time with the same source file
- **THEN** existing track records are updated, no duplicate rows are created
