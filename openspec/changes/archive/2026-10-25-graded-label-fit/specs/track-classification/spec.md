## MODIFIED Requirements

### Requirement: Batch classification of unlabeled tracks
The classify command MUST apply the trained classifier to every track in the database, using their stored CLAP embeddings combined with their standardized computed audio features. It MUST record the model's score for every label on every track it classifies, keyed by the model, whether or not the score clears the threshold. For each label whose score clears its threshold, it MUST create a `suggested` row only when the track has no row for that label. It MUST NOT change the fit or provenance of any existing row: a label the user has rated is already the answer. The standardization statistics persisted with the model MUST be applied; statistics MUST NOT be recomputed from the tracks being classified.

#### Scenario: Classify unbucketed tracks
- **WHEN** `curria classify` is run and a trained model exists
- **THEN** every track with an embedding has a score recorded for every label, and each label above its threshold for which the track has no row becomes a `suggested` row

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
