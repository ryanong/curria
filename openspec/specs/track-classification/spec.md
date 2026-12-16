# track-classification Specification

## Purpose

Define how a trained model is applied to unlabeled tracks: which tracks are
classified, how confidence is thresholded and stored, when re-classification
overwrites prior results, and the summary reported afterwards.

## Requirements

### Requirement: Batch classification of unlabeled tracks
The classify command MUST apply the trained classifier to every track in the database, using their stored CLAP and tagging embeddings combined with their standardized computed audio features. It MUST record the model's score for every label on every track it classifies, keyed by the model, whether or not the score clears the threshold. For each label whose score clears its threshold, it MUST create a `suggested` row only when the track has no row for that label. It MUST NOT change the fit or provenance of any existing row: a label the user has rated is already the answer. The standardization statistics persisted with the model MUST be applied; statistics MUST NOT be recomputed from the tracks being classified.

#### Scenario: Classify unbucketed tracks
- **WHEN** `curria classify` is run and a trained model exists
- **THEN** every track with both embeddings has a score recorded for every label, and each label above its threshold for which the track has no row becomes a `suggested` row

#### Scenario: Manually labeled track receives predictions for its other labels
- **WHEN** `curria classify` is run and a track has an `original` FLOWING row with fit 4, and the model scores it above threshold for both FLOWING and LYRICAL
- **THEN** a `suggested` LYRICAL row is created, both scores are recorded, and the FLOWING row's provenance and fit are unchanged

#### Scenario: Rejected label is not re-suggested
- **WHEN** a track's LYRICAL row has fit 1 and the model scores LYRICAL above threshold
- **THEN** the score is recorded and the row's fit remains 1

#### Scenario: Existing predictions are kept
- **WHEN** `curria classify` is run a second time without `--all`
- **THEN** rows created by the first run are unchanged, and only labels the track has no row for are added as suggestions

#### Scenario: No trained model
- **WHEN** `curria classify` is run but no trained model exists
- **THEN** an error is shown: `No trained model found. Run 'curria train' first.`

#### Scenario: Missing feature records
- **WHEN** `curria classify` is run and some tracks have no computed feature record
- **THEN** an actionable error directs the user to run the analysis pass, and those tracks are not classified against substituted feature values

#### Scenario: Track missing an embedding
- **WHEN** `curria classify` is run and some tracks lack a CLAP embedding or a tagging embedding
- **THEN** those tracks are not scored, the number skipped is reported with a direction to run `curria ingest`, and every other track is classified

### Requirement: Configurable confidence threshold
The classify command MUST apply the per-label confidence threshold calibrated at training time for each label. Labels with confidence below their own threshold MUST NOT be assigned. The command MUST accept a `--threshold` flag that overrides the calibrated thresholds with a single value for every label, for diagnostic use.

#### Scenario: Calibrated thresholds applied by default
- **WHEN** `curria classify` is run against a model carrying calibrated per-label thresholds
- **THEN** each label is assigned using its own calibrated threshold rather than a single shared cutoff

#### Scenario: Custom threshold
- **WHEN** `curria classify --threshold 0.7` is run
- **THEN** the calibrated thresholds are overridden and only labels with sigmoid output ≥ 0.7 are assigned to each track

#### Scenario: Model without calibrated thresholds
- **WHEN** `curria classify` is run against a model trained before per-label calibration existed
- **THEN** a single default cutoff is applied to every label and the report states that thresholds were not calibrated for this model

### Requirement: Confidence scores stored
Every score the classifier produces (sigmoid output) MUST be stored with the model that produced it, as specified by the label history. A row's displayed confidence MUST be its score under the latest model that scored the pair.

#### Scenario: Confidence persisted
- **WHEN** a track is classified
- **THEN** a score is stored for every label under the current model, and the latest scores are queryable via `curria list`

### Requirement: Re-classify support
Running `curria classify --all` MUST re-score every track under the current model and record the new scores, keeping earlier models' scores. It MUST remove `suggested` rows that have no fit and whose score under the current model no longer clears the threshold, and MUST create `suggested` rows for pairs that now clear it. Rows with a fit, and rows of any other provenance, MUST be preserved unchanged.

#### Scenario: Re-classify after retraining
- **WHEN** the model is retrained and `curria classify --all` is run
- **THEN** every unrated suggestion reflects the new model's scores and thresholds, and the previous model's scores remain stored

#### Scenario: Re-classify leaves manual labels alone
- **WHEN** `curria classify --all` is run and a track has a `suggested` STILL row the user rated 5, and the new model scores STILL below threshold
- **THEN** the STILL row and its fit are unchanged and the new score is recorded

### Requirement: Classification output report
After classification, the system MUST print a summary showing how many tracks were assigned to each label.

#### Scenario: Classification summary
- **WHEN** `curria classify` completes
- **THEN** a table is printed showing label name and count of tracks assigned to it

### Requirement: Feature attribution in predictions
The classify command MUST be able to report which computed features most influenced a track's predicted labels, so that a prediction can be inspected rather than taken on trust.

#### Scenario: Attribution reported
- **WHEN** a track is classified with attribution enabled
- **THEN** the computed features that most influenced each predicted label are reported alongside the confidence score

#### Scenario: Attribution excludes undefined features
- **WHEN** a classified track has undefined computed features
- **THEN** those features are absent from its attribution rather than reported as contributing

### Requirement: Unready labels are not published as reliable predictions
Classification MUST consult each label's readiness verdict. Scores for a label that has not met the readiness bar MUST be recorded as provisional. A `suggested` row with no fit whose latest score is provisional MUST be distinguishable in the database and MUST be excluded from default listings.

#### Scenario: Unready label prediction marked
- **WHEN** a track is classified and a label whose verdict is "not ready" exceeds its threshold
- **THEN** the score is stored as provisional, and the resulting suggestion is excluded from default listings

#### Scenario: Ready label prediction unaffected
- **WHEN** a track is classified and a label whose verdict is "ready" exceeds its threshold
- **THEN** the suggestion is stored and listed as before

#### Scenario: Gate does not silently discard
- **WHEN** suggestions are withheld for an unready label
- **THEN** they remain inspectable rather than being discarded, so that the label's failure can be diagnosed

### Requirement: Gated labels reported
After classification, the system MUST report which labels were gated and which readiness criterion each failed.

#### Scenario: Gated labels named in summary
- **WHEN** `curria classify` completes on a library where one label is not ready
- **THEN** the summary names that label, states that its predictions were gated, and identifies the criterion it failed

#### Scenario: No labels gated
- **WHEN** every label has met the readiness bar
- **THEN** the summary reports that no labels were gated

### Requirement: Gate can be disabled
The system MUST provide a flag that disables the readiness gate, restoring unconditional classification behaviour.

#### Scenario: Gate disabled
- **WHEN** classification is run with the gate disabled
- **THEN** predictions for every label are stored with ordinary provenance, and the report states the gate was disabled

### Requirement: Unverified models are not gated
A model against which no readiness measurement has been performed MUST be treated as unverified rather than unready, and MUST NOT have its predictions gated. The system MUST report that readiness is unverified.

#### Scenario: Model predating readiness measurement
- **WHEN** `curria classify` is run against a model with no stored readiness verdicts
- **THEN** predictions are stored with ordinary provenance and the report states that label readiness is unverified
