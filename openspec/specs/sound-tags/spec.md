# sound-tags Specification

## Purpose

Give the user tags that describe a plain sound, found by CLAP likeness to a vetted term with a threshold set by curria, so that they apply instantly and need no teaching.

## Requirements

### Requirement: Vetted vocabulary
Sound tags MUST come only from a vocabulary of terms shipped with the app, each with a group and a threshold set by curria. Users MUST NOT create sound tags from free text or change a term's threshold.

#### Scenario: Unknown text
- **WHEN** the user tries to save a sound tag for text that is not a vocabulary term
- **THEN** no sound tag is created

### Requirement: Membership by CLAP likeness
A song MUST have a sound tag exactly when its CLAP likeness to the term is at or above the term's threshold, unless the user switched that sound tag on or off for that song. Membership MUST apply as soon as the sound tag is saved, and to a new song as soon as its embedding exists.

#### Scenario: Saved
- **WHEN** the user saves "tribal drums" and 214 songs are at or above its threshold
- **THEN** those 214 songs have the sound tag immediately

#### Scenario: New song
- **WHEN** a new song is ingested and its likeness to a saved term is above the threshold
- **THEN** it has that sound tag once ingestion finishes

### Requirement: Switched by hand
The user MUST be able to switch a sound tag off for a song that has it, and on for a song that does not. The choice MUST be kept for good, through new analyses and threshold changes, and MUST be written to the song's genre like any change.

#### Scenario: Switched off stays off
- **WHEN** the user switches "tribal drums" off for Farewell Waltz and the song is analysed again above the threshold
- **THEN** Farewell Waltz still does not have "tribal drums"

#### Scenario: Switched on
- **WHEN** the user adds "female vocal" to a song below its threshold
- **THEN** the song has "female vocal" and keeps it

### Requirement: Not trained
Sound tags MUST NOT be used as training examples, MUST NOT be offered for teaching, and MUST NOT appear in readiness checks.

#### Scenario: Training
- **WHEN** classifiers are trained
- **THEN** no sound tag membership is used as a label

### Requirement: Written to genre
A sound tag MUST be written to the genre of its songs' files like any tag, using the term as its name. Removing a sound tag MUST remove it from those files.

#### Scenario: Remove a sound tag
- **WHEN** the user removes the "piano" sound tag
- **THEN** `piano` is removed from the genre of every file it was written to

### Requirement: Kept apart from personal tags
Tag lists MUST show whether each tag is a personal tag or a sound tag. A sound tag MUST NOT become a personal tag, and a name MUST NOT be both.

#### Scenario: Name clash
- **WHEN** a personal tag `Piano` exists and the user picks the term "piano"
- **THEN** the app says the name is taken and does not save
