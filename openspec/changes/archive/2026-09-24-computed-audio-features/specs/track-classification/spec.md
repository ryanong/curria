## MODIFIED Requirements

### Requirement: Batch classification of unlabeled tracks
The classify command MUST apply the trained classifier to all tracks in the database that do not yet have predicted labels, using their stored CLAP embeddings combined with their standardized computed audio features. The standardization statistics persisted with the model MUST be applied; statistics MUST NOT be recomputed from the tracks being classified.

#### Scenario: Classify unbucketed tracks
- **WHEN** `curria classify` is run and a trained model exists
- **THEN** all tracks without predicted labels have multi-label predictions computed from their embeddings and computed features, and stored in the database

#### Scenario: No trained model
- **WHEN** `curria classify` is run but no trained model exists
- **THEN** an error is shown: `No trained model found. Run 'curria train' first.`

#### Scenario: Missing feature records
- **WHEN** `curria classify` is run and some tracks have no computed feature record
- **THEN** an actionable error directs the user to run the analysis pass, and those tracks are not classified against substituted feature values

## ADDED Requirements

### Requirement: Feature attribution in predictions
The classify command MUST be able to report which computed features most influenced a track's predicted labels, so that a prediction can be inspected rather than taken on trust.

#### Scenario: Attribution reported
- **WHEN** a track is classified with attribution enabled
- **THEN** the computed features that most influenced each predicted label are reported alongside the confidence score

#### Scenario: Attribution excludes undefined features
- **WHEN** a classified track has undefined computed features
- **THEN** those features are absent from its attribution rather than reported as contributing
