# library-import Specification

## Purpose

Define how external DJ libraries and raw file tags are read into a single
normalized track catalogue: the supported sources, the tolerant metadata schema
they resolve to, and the rule that tag-derived values stay out of model inputs
so that importing richer tags cannot change a classification result.

## Requirements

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

### Requirement: Raw tag directory scan
The system MUST scan a directory recursively, reading tags from all supported audio files, as a fallback import method. Tag reading MUST be format-aware, supporting ID3v2, MP4/iTunes atoms, Vorbis comments and RIFF INFO.

#### Scenario: Directory scan import
- **WHEN** `curria import --scan /path/to/music` is run
- **THEN** all audio files in the directory tree are scanned, tag metadata is extracted, and tracks are added to the database

#### Scenario: MP4 atom coverage
- **WHEN** an `.m4a` file is scanned
- **THEN** its MP4 metadata atoms are read and title, artist, album, album artist, composer, genre, year, track number and key are populated where present

### Requirement: Normalized TrackMetadata schema
All import sources MUST produce a unified `TrackMetadata` struct with the following fields: `path` (required), `title`, `artist`, `album`, `album_artist`, `composer`, `genre`, `year`, `track_number`, `disc_number`, `bpm`, `key`, `rating`, `custom_tags`, `duration_secs`, `color_label`, `play_count`. All fields except `path` MUST be optional.

All fields in this struct are tag-derived and MUST be treated as display and filtering data only. They MUST NOT be used as inputs to the classifier.

#### Scenario: Cross-source consistency
- **WHEN** the same track is present in both a Rekordbox export and via a tag scan
- **THEN** the Rekordbox metadata takes precedence (richer source wins on conflict)

#### Scenario: Extended tag extraction
- **WHEN** `curria import --scan` reads a file carrying album artist, composer, year, track number and disc number tags
- **THEN** all five values are extracted and stored

#### Scenario: Partial tag coverage tolerated
- **WHEN** a file carries no composer or year tag
- **THEN** those fields are stored as `NULL`, the track is imported successfully, and no imputed or placeholder value is substituted

### Requirement: Tag-derived values excluded from model inputs
The system MUST NOT pass any tag-derived field into the classifier feature vector, and MUST NOT derive model features from the presence or absence of a tag. This includes derived indicator values, sentinel imputations, and cohort-mean imputations of tag-derived fields.

#### Scenario: No missingness indicator
- **WHEN** the classifier feature vector is constructed
- **THEN** it contains no value that encodes whether any tag was present for that track

#### Scenario: Import does not affect classification
- **WHEN** a track is re-imported with richer tag metadata than before, without re-ingesting its audio
- **THEN** its classification result is unchanged

### Requirement: Upsert on re-import
Re-importing a library source MUST update existing track metadata without creating duplicate database records. Track identity SHALL be determined by normalized file path.

#### Scenario: Re-import updates metadata
- **WHEN** `curria import` is run a second time with the same source file
- **THEN** existing track records are updated, no duplicate rows are created
