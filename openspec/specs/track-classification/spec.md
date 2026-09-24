# track-classification Specification

## Purpose

Define how a trained model is applied to unlabeled tracks: which tracks are
classified, how confidence is thresholded and stored, when re-classification
overwrites prior results, and the summary reported afterwards.

## Requirements

### Requirement: Batch classification of unlabeled tracks
The classify command MUST apply the trained classifier to all tracks in the database that do not yet have predicted labels, using their stored CLAP embeddings.

#### Scenario: Classify unbucketed tracks
- **WHEN** `curria classify` is run and a trained model exists
- **THEN** all tracks without predicted labels have multi-label predictions computed and stored in the database

#### Scenario: No trained model
- **WHEN** `curria classify` is run but no trained model exists
- **THEN** an error is shown: `No trained model found. Run 'curria train' first.`

### Requirement: Configurable confidence threshold
The classify command MUST accept a `--threshold` flag (default: 0.5) that sets the sigmoid activation cutoff for assigning a label. Labels with confidence below the threshold MUST NOT be assigned.

#### Scenario: Custom threshold
- **WHEN** `curria classify --threshold 0.7` is run
- **THEN** only labels with sigmoid output ≥ 0.7 are assigned to each track

### Requirement: Confidence scores stored
Predicted label confidence scores (sigmoid outputs) MUST be stored alongside the binary label assignments in the database.

#### Scenario: Confidence persisted
- **WHEN** a track is classified
- **THEN** both the boolean label assignment and the raw confidence score are stored, queryable via `curria list`

### Requirement: Re-classify support
Running `curria classify --all` MUST re-classify all tracks including those with existing predictions, overwriting previous results.

#### Scenario: Re-classify after retraining
- **WHEN** the model is retrained and `curria classify --all` is run
- **THEN** all predicted labels are updated with the new model's predictions

### Requirement: Classification output report
After classification, the system MUST print a summary showing how many tracks were assigned to each label.

#### Scenario: Classification summary
- **WHEN** `curria classify` completes
- **THEN** a table is printed showing label name and count of tracks assigned to it
