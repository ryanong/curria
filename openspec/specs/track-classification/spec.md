# track-classification Specification

## Purpose

Define how a trained model is applied to unlabeled tracks: which tracks are
classified, how confidence is thresholded and stored, when re-classification
overwrites prior results, and the summary reported afterwards.
## Requirements
### Requirement: Batch classification of unlabeled tracks
The classify command MUST apply the trained classifier to every track in the database, using their stored CLAP embeddings combined with their standardized computed audio features. For each track it MUST store a prediction only for labels the track does not already carry, whether manually assigned or previously predicted: a label the user has assigned is already the answer, and an existing prediction is kept rather than duplicated. Tracks carrying manual labels MUST still receive predictions for their other labels. The standardization statistics persisted with the model MUST be applied; statistics MUST NOT be recomputed from the tracks being classified.

#### Scenario: Classify unbucketed tracks
- **WHEN** `curria classify` is run and a trained model exists
- **THEN** every track with an embedding has multi-label predictions computed from its embedding and computed features, and each label above its threshold that the track does not already carry is stored as a prediction

#### Scenario: Manually labeled track receives predictions for its other labels
- **WHEN** `curria classify` is run and a track carries the manual label FLOWING, and the model scores it above threshold for both FLOWING and LYRICAL
- **THEN** a LYRICAL prediction is stored for the track, no FLOWING prediction is stored, and its manual FLOWING label is unchanged

#### Scenario: Existing predictions are kept
- **WHEN** `curria classify` is run a second time without `--all`
- **THEN** predictions stored by the first run are unchanged, and only labels the track carries neither manually nor as a prediction are added

#### Scenario: No trained model
- **WHEN** `curria classify` is run but no trained model exists
- **THEN** an error is shown: `No trained model found. Run 'curria train' first.`

#### Scenario: Missing feature records
- **WHEN** `curria classify` is run and some tracks have no computed feature record
- **THEN** an actionable error directs the user to run the analysis pass, and those tracks are not classified against substituted feature values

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
Predicted label confidence scores (sigmoid outputs) MUST be stored alongside the binary label assignments in the database.

#### Scenario: Confidence persisted
- **WHEN** a track is classified
- **THEN** both the boolean label assignment and the raw confidence score are stored, queryable via `curria list`

### Requirement: Re-classify support
Running `curria classify --all` MUST clear every track's existing predictions and re-classify every track, overwriting previous predictions. Manual labels MUST be preserved, and MUST still suppress a prediction of the same label on the same track.

#### Scenario: Re-classify after retraining
- **WHEN** the model is retrained and `curria classify --all` is run
- **THEN** all predicted labels are replaced with the new model's predictions

#### Scenario: Re-classify leaves manual labels alone
- **WHEN** `curria classify --all` is run and a track carries the manual label STILL
- **THEN** the track's STILL manual label is unchanged, no STILL prediction is stored for it, and predictions for its other labels are replaced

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
Classification MUST consult each label's readiness verdict. Predictions for a label that has not met the readiness bar MUST NOT be stored with the same provenance as predictions for labels that have. Such predictions MUST be distinguishable in the database and MUST be excluded from default listings.

#### Scenario: Unready label prediction marked
- **WHEN** a track is classified and a label whose verdict is "not ready" exceeds its threshold
- **THEN** the prediction is stored with a provenance distinguishing it from predictions of ready labels, and is excluded from default listings

#### Scenario: Ready label prediction unaffected
- **WHEN** a track is classified and a label whose verdict is "ready" exceeds its threshold
- **THEN** the prediction is stored and listed as before

#### Scenario: Gate does not silently discard
- **WHEN** predictions are withheld for an unready label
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

