## MODIFIED Requirements

### Requirement: Label discovery from folder structure
The train command MUST discover label names from the subdirectory names of the provided labeled music directory. Each subdirectory name becomes a label. No hardcoded label names SHALL exist in the application. Tracks found in a label's folder MUST be seeded for that label as `original` rows with fit 4, following the label-fit seeding rules.

#### Scenario: Folder-based label discovery
- **WHEN** `curria train /path/to/bucketed` is run and the directory contains subdirectories `flow/`, `staccato/`, `chaos/`
- **THEN** the labels `flow`, `staccato`, `chaos` are registered and tracks in each folder are seeded for that label at fit 4

### Requirement: CSV sidecar label support
The train command MUST also accept a CSV file mapping track paths to one or more labels, enabling multi-label assignments that folder structure cannot express. Each listed (track, label) pair MUST be seeded as an `original` row with fit 4, following the label-fit seeding rules.

#### Scenario: CSV label assignment
- **WHEN** `curria train --labels labels.csv` is run with a CSV of format `path, label1, label2, ...`
- **THEN** tracks are seeded for all listed labels at fit 4, and the training set is derived from fit

### Requirement: Model persistence
The trained classifier weights MUST be saved to the SQLite database and versioned with a timestamp. Each model MUST record the time its label snapshot was taken (`trained_as_of`), so that its training set can be reconstructed from the label history. The most recent trained model SHALL be used by default for classification.

#### Scenario: Model saved after training
- **WHEN** training completes successfully
- **THEN** the model weights, label mapping, training timestamp, and `trained_as_of` are stored in the database

## ADDED Requirements

### Requirement: Training set derived from fit
The training set MUST be derived from label fits as specified by label-fit: fit ≥ 4 positive, fit ≤ 2 negative, otherwise excluded. A track MUST be included in training when it has at least one positive or negative example for any label. For a label a track has no included fit for, the track MUST be treated as a negative example of that label, as before this change.

#### Scenario: Explicit negative included
- **WHEN** a track has only a LYRICAL row with fit 1
- **THEN** the track is in the training set as a negative example of LYRICAL

#### Scenario: Track with only borderline fits excluded
- **WHEN** a track's only row is LYRICAL with fit 3
- **THEN** the track is not in the training set

### Requirement: Training as of a date
The train command MUST accept an `--as-of` time and, when given, MUST derive the training set from each pair's fit as of that time. The resulting model's `trained_as_of` MUST be that time. Without `--as-of`, `trained_as_of` MUST be the time training began.

#### Scenario: Training against an earlier snapshot
- **WHEN** `curria train --as-of 2026-03-01` is run and a track's LYRICAL fit was 4 on that date but is 1 now
- **THEN** the track is a positive LYRICAL example and the model's `trained_as_of` is 2026-03-01
