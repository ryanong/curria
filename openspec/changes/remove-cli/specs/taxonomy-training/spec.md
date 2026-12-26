# Spec Delta

## MODIFIED Requirements

### Requirement: Multi-label linear classifier training
The system MUST train a linear classifier head (feature_dim → num_labels, sigmoid activation) using binary cross-entropy loss over the stored track-level CLAP embeddings and tagging embeddings of labeled tracks, concatenated with standardized computed audio features. Both embeddings MUST enter the feature vector at unit length, without fitted standardization. The classifier feature vector MUST consist solely of audio-derived values. Tag-derived metadata — including but not limited to BPM, musical key, genre, year and loudness read from file tags — MUST NOT be included in the classifier feature vector under any option or configuration.

A feature MAY be included in the classifier feature vector only if it is available for every track by construction. Computed audio features satisfy this condition because audio is present for every track. Tag-derived fields do not, because their availability is determined by file provenance.

Computed features MUST be standardized before entering the linear head. Standardization statistics MUST be computed on the training split only and MUST be persisted alongside the model weights, so that the identical transform is applied to tracks at classification time.

No constant sentinel value may stand in for an absent or undefined computed feature. Undefined values MUST be conveyed through an accompanying confidence feature rather than a magic value.

#### Scenario: Successful training
- **WHEN** training is run with labeled tracks that all have stored embeddings and feature records
- **THEN** a linear classifier is trained over feature vectors combining the 512-dimensional CLAP embedding and the 1024-dimensional tagging embedding with standardized computed audio features, and saved to the database with per-label training accuracy reported

#### Scenario: Tag metadata excluded from features
- **WHEN** the feature vector is constructed for a track that has BPM, key and genre tags present
- **THEN** the feature vector is bit-identical to the vector built for the same embeddings and same computed features with all tags absent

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
- **WHEN** some labeled tracks lack a CLAP embedding or a tagging embedding
- **THEN** an error says how many tracks have not been listened to; training is aborted

#### Scenario: Missing feature records warning
- **WHEN** some labeled tracks do not yet have computed feature records
- **THEN** the user is warned and directed to run the analysis pass; training is aborted

#### Scenario: Stale embeddings rejected
- **WHEN** some labeled tracks have CLAP embeddings, tagging embeddings or feature records at an older version
- **THEN** the user is warned and directed to bring them current; training is aborted

### Requirement: Zero-shot baseline
Before training, the system MUST optionally compute zero-shot accuracy using CLAP's text encoder with the label names as prompts, providing a baseline to compare trained classifier performance against.

#### Scenario: Zero-shot baseline report
- **WHEN** training is run with the zero-shot baseline
- **THEN** zero-shot accuracy per label is in the result

### Requirement: Feature layout recorded with the model
The trained model MUST record the feature layout it was trained under, including the version of the tagging embedding. Classification MUST refuse to apply a model whose recorded layout does not match the layout the current build produces, or that records no layout. The check MUST run before the model's weights are read.

#### Scenario: Layout recorded at training time
- **WHEN** a model is trained
- **THEN** the feature layout used to build its inputs is stored with the model weights and label map

#### Scenario: Layout mismatch refused
- **WHEN** a stored model's feature layout does not match the layout the current build produces
- **THEN** classification fails with an error naming both layouts and the action required, rather than producing predictions from mismatched features

#### Scenario: Model trained before tagging embeddings
- **WHEN** classification is run with a model trained on CLAP embeddings alone
- **THEN** an error states that the model's layout is out of date and says that the model must be trained again, and no scores or labels are written

#### Scenario: Model trained on an older tagging embedding
- **WHEN** a stored model was trained on an earlier version of the tagging embedding
- **THEN** it is refused in the same way

### Requirement: Default training settings fit the head
Training's default epoch count and learning rate MUST be large enough for the linear head to fit a library of around a thousand labeled tracks, so that a readiness verdict reflects the labels rather than an unfinished fit. The defaults MUST be 500 epochs at learning rate 0.01, and a client MUST be able to override them. Readiness learning curves MUST use the same settings as the production fit.

#### Scenario: Defaults applied
- **WHEN** training is run without overrides
- **THEN** the classifier is trained for 500 epochs at learning rate 0.01

#### Scenario: Overrides respected
- **WHEN** training is run with 100 epochs at learning rate 0.001
- **THEN** the classifier is trained for 100 epochs at learning rate 0.001

### Requirement: Training as of a date
Training MUST accept an as-of time and, when given, MUST derive the training set from each pair's fit as of that time. The resulting model's `trained_as_of` MUST be that time. Without one, `trained_as_of` MUST be the time training began.

#### Scenario: Training against an earlier snapshot
- **WHEN** training is run as of 2026-03-01 and a track's LYRICAL fit was 4 on that date but is 1 now
- **THEN** the track is a positive LYRICAL example and the model's `trained_as_of` is 2026-03-01
