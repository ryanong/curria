# library-import Specification

## Purpose

Define how external DJ libraries and raw file tags are read into a single
normalized track catalogue: the supported sources, the tolerant metadata schema
they resolve to, and the rule that tag-derived values stay out of model inputs
so that importing richer tags cannot change a classification result.
## Requirements
### Requirement: Normalized TrackMetadata schema
All home adapters MUST produce a unified `TrackMetadata` struct with the following fields: `path` (required), `title`, `artist`, `album`, `album_artist`, `composer`, `genre`, `year`, `track_number`, `disc_number`, `bpm`, `key`, `rating`, `custom_tags`, `duration_secs`, `color_label`, `play_count`. All fields except `path` MUST be optional.

All fields in this struct are tag-derived and MUST be treated as display and filtering data only. They MUST NOT be used as inputs to the classifier.

#### Scenario: Cross-source consistency
- **WHEN** a Rekordbox home holds a title for a track that differs from the title tag in its audio file
- **THEN** the Rekordbox title is stored

#### Scenario: Extended tag extraction
- **WHEN** a playlist-file home syncs a file carrying album artist, composer, year, track number and disc number tags
- **THEN** all five values are extracted and stored

#### Scenario: MP4 atom coverage
- **WHEN** a playlist-file home syncs an `.m4a` file
- **THEN** its MP4 metadata atoms are read and title, artist, album, album artist, composer, genre, year, track number and key are populated where present

#### Scenario: Partial tag coverage tolerated
- **WHEN** a file carries no composer or year tag
- **THEN** those fields are stored as `NULL`, the track syncs successfully, and no imputed or placeholder value is substituted

### Requirement: Tag-derived values excluded from model inputs
The system MUST NOT pass any tag-derived field into the classifier feature vector, and MUST NOT derive model features from the presence or absence of a tag. This includes derived indicator values, sentinel imputations, and cohort-mean imputations of tag-derived fields.

#### Scenario: No missingness indicator
- **WHEN** the classifier feature vector is constructed
- **THEN** it contains no value that encodes whether any tag was present for that track

#### Scenario: Import does not affect classification
- **WHEN** a track is re-synced with richer metadata than before, without re-ingesting its audio
- **THEN** its classification result is unchanged

