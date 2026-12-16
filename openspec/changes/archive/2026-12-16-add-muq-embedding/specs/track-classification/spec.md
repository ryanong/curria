## MODIFIED Requirements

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
