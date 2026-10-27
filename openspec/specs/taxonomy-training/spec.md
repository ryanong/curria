# taxonomy-training Specification

## Purpose

Define how labels are discovered from folder structure or a CSV sidecar, how the
multi-label linear classifier is trained from stored audio-derived embeddings,
and how its accuracy is stratified, baselined and persisted — with tag-derived
metadata confined to validation data.
## Requirements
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
After training, the system MUST report held-out accuracy stratified by file format and by duration bucket, and MUST report accuracy per label alongside each label's prevalence-derived baseline, in addition to the overall figure. Stratified reporting exists so that divergence across strata — which indicates the model is reading file provenance or duration rather than audio content — is visible to the user. Per-label reporting exists so that a label performing poorly cannot be concealed by a high overall figure driven by a common label.

#### Scenario: Format-stratified report
- **WHEN** training completes on a library containing both mp3 and m4a files
- **THEN** held-out accuracy is reported for mp3 tracks and m4a tracks separately alongside the overall figure

#### Scenario: Duration-stratified report
- **WHEN** training completes on a library with a wide duration range
- **THEN** held-out accuracy is reported per duration bucket alongside the overall figure

#### Scenario: Per-label report
- **WHEN** training completes on a library with an imbalanced label distribution
- **THEN** held-out accuracy is reported for each label individually, alongside that label's prevalence-derived baseline and example count

#### Scenario: Weak label not concealed by overall figure
- **WHEN** one label scores far below the others while the overall figure remains high
- **THEN** the weak label is visible in the report and is identified as such

### Requirement: Tag-derived values retained as validation data
Tag-derived BPM and key MUST remain available for validation of future computed estimators. The system MUST NOT delete or overwrite tag-derived values when computed equivalents are introduced.

#### Scenario: Tag values preserved
- **WHEN** a track has a BPM value read from its file tags
- **THEN** that value remains queryable and is not consumed, altered, or removed by training or classification

### Requirement: Minimum examples warning
The system MUST report, for every label, whether it has enough examples to be usable, using the measured example count from that label's learning curve rather than a fixed constant. Where a label has not reached the readiness bar, the system MUST report whether the evidence indicates that more examples are expected to help, are not expected to help, or that the result is inconclusive.

#### Scenario: Low example count warning
- **WHEN** a label has fewer examples than the count its learning curve shows to be sufficient
- **THEN** a warning is printed naming the label, its current example count, and the measured count required

#### Scenario: More examples will not help
- **WHEN** a label has plateaued below the readiness bar
- **THEN** the warning states that additional examples of that label are not expected to help, and identifies the feature space rather than the example count as the limitation

#### Scenario: Sufficient examples
- **WHEN** a label has at least the measured sufficient count and meets the readiness bar
- **THEN** no warning is printed for that label

### Requirement: Zero-shot baseline
Before training, the system MUST optionally compute zero-shot accuracy using CLAP's text encoder with the label names as prompts, providing a baseline to compare trained classifier performance against.

#### Scenario: Zero-shot baseline report
- **WHEN** `curria train --zero-shot-baseline` is run
- **THEN** zero-shot accuracy per label is printed before training begins

### Requirement: Model persistence
The trained classifier weights MUST be saved to the SQLite database and versioned with a timestamp. Each model MUST record the time its label snapshot was taken (`trained_as_of`), so that its training set can be reconstructed from the label history. The most recent trained model SHALL be used by default for classification.

#### Scenario: Model saved after training
- **WHEN** training completes successfully
- **THEN** the model weights, label mapping, training timestamp, and `trained_as_of` are stored in the database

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

### Requirement: Class imbalance handling measured, not assumed
Any change to the training objective intended to help under-represented labels MUST be evaluated over repeated held-out splits and reported per label, including its effect on the labels it does not help. Such a change MUST NOT be adopted on the basis of the overall accuracy figure alone.

#### Scenario: Imbalance handling evaluated per label
- **WHEN** a class-weighted objective is evaluated against the unweighted objective
- **THEN** the effect on every label is reported individually, including labels whose accuracy decreases

#### Scenario: Adoption requires measured benefit
- **WHEN** a class-weighted objective does not measurably improve the under-represented label over repeated splits
- **THEN** it is not adopted, and the measurement is reported

### Requirement: Feature layout recorded with the model
The trained model MUST record the feature layout it was trained under. Classification MUST refuse to apply a model whose recorded layout does not match the layout the current build produces.

#### Scenario: Layout recorded at training time
- **WHEN** a model is trained
- **THEN** the feature layout used to build its inputs is stored with the model weights and label map

#### Scenario: Layout mismatch refused
- **WHEN** a stored model's feature layout does not match the layout the current build produces
- **THEN** classification fails with an error naming both layouts and the action required, rather than producing predictions from mismatched features

### Requirement: Per-label threshold calibration
Training MUST calibrate a confidence threshold for each label on held-out data, and MUST store those thresholds with the model. A single threshold MUST NOT be assumed to suit labels of differing prevalence and quality.

#### Scenario: Thresholds calibrated per label
- **WHEN** training completes
- **THEN** a confidence threshold is calibrated for each label on held-out data and stored with the model

#### Scenario: Calibration reported
- **WHEN** thresholds are calibrated
- **THEN** each label's chosen threshold is reported alongside the performance it achieves at that threshold

### Requirement: Default training settings fit the head
The train command's default epoch count and learning rate MUST be large enough for the linear head to fit a library of around a thousand labeled tracks, so that a readiness verdict reflects the labels rather than an unfinished fit. The defaults MUST be 500 epochs at learning rate 0.01, and the `--epochs` and `--lr` flags MUST override them. Readiness learning curves MUST use the same settings as the production fit.

#### Scenario: Defaults applied
- **WHEN** `curria train` is run without `--epochs` or `--lr`
- **THEN** the classifier is trained for 500 epochs at learning rate 0.01

#### Scenario: Overrides respected
- **WHEN** `curria train --epochs 100 --lr 0.001` is run
- **THEN** the classifier is trained for 100 epochs at learning rate 0.001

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

