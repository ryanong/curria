# taxonomy-training Specification

## Purpose

Define how labels are discovered from folder structure or a CSV sidecar, how the
multi-label linear classifier is trained from stored audio-derived embeddings,
and how its accuracy is stratified, baselined and persisted — with tag-derived
metadata confined to validation data.
## Requirements
### Requirement: Label discovery from folder structure
The train command MUST discover label names from the subdirectory names of the provided labeled music directory. Each subdirectory name becomes a label. No hardcoded label names SHALL exist in the application.

#### Scenario: Folder-based label discovery
- **WHEN** `curria train /path/to/bucketed` is run and the directory contains subdirectories `flow/`, `staccato/`, `chaos/`
- **THEN** the labels `flow`, `staccato`, `chaos` are registered and tracks in each folder are assigned that label

### Requirement: CSV sidecar label support
The train command MUST also accept a CSV file mapping track paths to one or more labels, enabling multi-label assignments that folder structure cannot express.

#### Scenario: CSV label assignment
- **WHEN** `curria train --labels labels.csv` is run with a CSV of format `path, label1, label2, ...`
- **THEN** tracks are assigned all listed labels as a multi-label training set

### Requirement: Multi-label linear classifier training
The system MUST train a linear classifier head (feature_dim → num_labels, sigmoid activation) using binary cross-entropy loss over the stored track-level CLAP embeddings of labeled tracks, concatenated with standardized computed audio features. The classifier feature vector MUST consist solely of audio-derived values. Tag-derived metadata — including but not limited to BPM, musical key, genre, year and loudness read from file tags — MUST NOT be included in the classifier feature vector under any flag or configuration.

A feature MAY be included in the classifier feature vector only if it is available for every track by construction. Computed audio features satisfy this condition because audio is present for every track. Tag-derived fields do not, because their availability is determined by file provenance.

Computed features MUST be standardized before entering the linear head. Standardization statistics MUST be computed on the training split only and MUST be persisted alongside the model weights, so that the identical transform is applied to tracks at classification time.

No constant sentinel value may stand in for an absent or undefined computed feature. Undefined values MUST be conveyed through an accompanying confidence feature rather than a magic value.

#### Scenario: Successful training
- **WHEN** `curria train` is run with labeled tracks that all have stored embeddings and feature records
- **THEN** a linear classifier is trained over feature vectors combining the 512-dimensional embedding with standardized computed audio features, and saved to the database with per-label training accuracy reported

#### Scenario: Tag metadata excluded from features
- **WHEN** the feature vector is constructed for a track that has BPM, key and genre tags present
- **THEN** the feature vector is bit-identical to the vector built for the same embedding and same computed features with all tags absent

#### Scenario: Standardization fit on training split only
- **WHEN** a model is trained on a subset of the library
- **THEN** feature means and scales are computed from the training split alone, excluding held-out tracks, and are persisted with the model

#### Scenario: Standardization reapplied at classification time
- **WHEN** a previously unseen track is classified
- **THEN** the persisted standardization statistics from training are applied, and statistics are not recomputed from the track being classified

#### Scenario: Undefined feature conveyed by confidence
- **WHEN** a track with no detectable pulse is used for training or classification
- **THEN** its feature vector conveys pulse absence through `beat_confidence` and contains no fabricated tempo value

#### Scenario: Tempo encoded so a non-monotonic relation is learnable
- **WHEN** computed tempo is placed in a feature vector
- **THEN** it is encoded as activations across overlapping tempo bands rather than as a single scalar, so that a label associated with one tempo range is learnable by a linear head

#### Scenario: Metrically equivalent tempos encode alike
- **WHEN** two tracks are analysed whose reported tempos differ by a factor of two
- **THEN** their tempo encodings agree, and the stored candidate list remains unresolved so the metrical ambiguity stays inspectable

#### Scenario: Pulse absence encoded without a substituted value
- **WHEN** a track with no reported tempo is encoded
- **THEN** every tempo band reads as no evidence, and no band is filled from a cohort statistic or from a tag value

#### Scenario: Missing embeddings warning
- **WHEN** some labeled tracks do not yet have stored embeddings
- **THEN** the user is warned and prompted to run `curria ingest` first; training is aborted

#### Scenario: Missing feature records warning
- **WHEN** some labeled tracks do not yet have computed feature records
- **THEN** the user is warned and directed to run the analysis pass; training is aborted

#### Scenario: Stale embeddings rejected
- **WHEN** some labeled tracks have embeddings or feature records at an older analyzer version
- **THEN** the user is warned and directed to bring them current; training is aborted

### Requirement: Stratified accuracy reporting
After training, the system MUST report held-out accuracy stratified by file format and by duration bucket, in addition to the overall figure. Stratified reporting exists so that divergence across strata — which indicates the model is reading file provenance or duration rather than audio content — is visible to the user.

#### Scenario: Format-stratified report
- **WHEN** training completes on a library containing both mp3 and m4a files
- **THEN** held-out accuracy is reported for mp3 tracks and m4a tracks separately alongside the overall figure

#### Scenario: Duration-stratified report
- **WHEN** training completes on a library with a wide duration range
- **THEN** held-out accuracy is reported per duration bucket alongside the overall figure

### Requirement: Tag-derived values retained as validation data
Tag-derived BPM and key MUST remain available for validation of future computed estimators. The system MUST NOT delete or overwrite tag-derived values when computed equivalents are introduced.

#### Scenario: Tag values preserved
- **WHEN** a track has a BPM value read from its file tags
- **THEN** that value remains queryable and is not consumed, altered, or removed by training or classification

### Requirement: Minimum examples warning
The system MUST warn the user if any label has fewer than 20 labeled examples, as classifier accuracy may be poor.

#### Scenario: Low example count warning
- **WHEN** a label has fewer than 20 training examples
- **THEN** a warning is printed: `Warning: label 'X' has only N examples. Consider labeling more tracks for better accuracy.`

### Requirement: Zero-shot baseline
Before training, the system MUST optionally compute zero-shot accuracy using CLAP's text encoder with the label names as prompts, providing a baseline to compare trained classifier performance against.

#### Scenario: Zero-shot baseline report
- **WHEN** `curria train --zero-shot-baseline` is run
- **THEN** zero-shot accuracy per label is printed before training begins

### Requirement: Model persistence
The trained classifier weights MUST be saved to the SQLite database and versioned with a timestamp. The most recent trained model SHALL be used by default for classification.

#### Scenario: Model saved after training
- **WHEN** training completes successfully
- **THEN** the model weights and label mapping are stored in the database with a training timestamp

### Requirement: Incremental feature group evaluation
Computed feature groups MUST be integrated into the classifier feature vector one group at a time, with held-out accuracy measured after each group. A feature group that does not improve held-out accuracy MUST NOT be retained in the classifier feature vector, but MUST remain stored and available for search and display. Storage of a feature and its use as a model input are separate decisions.

#### Scenario: Group improves accuracy
- **WHEN** a feature group is added and held-out accuracy improves
- **THEN** the group is retained in the classifier feature vector and the measured improvement is reported

#### Scenario: Group does not improve accuracy
- **WHEN** a feature group is added and held-out accuracy does not improve
- **THEN** the group is removed from the classifier feature vector, remains available for search and display, and the result is reported

#### Scenario: Confound guards continue to pass
- **WHEN** any feature group is integrated
- **THEN** the leak test still reports accuracy at base rate, and format-stratified and duration-stratified accuracy figures are reported alongside the overall figure

