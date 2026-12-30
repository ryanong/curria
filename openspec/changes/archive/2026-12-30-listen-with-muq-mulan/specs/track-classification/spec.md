# Spec Delta

## MODIFIED Requirements

### Requirement: Batch classification of unlabeled tracks
Classification MUST apply the trained classifier to every track in the database, using their stored matching and tagging embeddings combined with their standardized computed audio features. It MUST record the model's score for every label on every track it classifies, keyed by the model, whether or not the score clears the threshold. For each label whose score clears its threshold, it MUST create a `suggested` row only when the track has no row for that label. It MUST NOT change the fit or provenance of any existing row: a label the user has rated is already the answer. The standardization statistics persisted with the model MUST be applied; statistics MUST NOT be recomputed from the tracks being classified.

#### Scenario: Classify unbucketed tracks
- **WHEN** classification is run and a trained model exists
- **THEN** every track with both embeddings has a score recorded for every label, and each label above its threshold for which the track has no row becomes a `suggested` row

#### Scenario: Manually labeled track receives predictions for its other labels
- **WHEN** classification is run and a track has an `original` FLOWING row with fit 4, and the model scores it above threshold for both FLOWING and LYRICAL
- **THEN** a `suggested` LYRICAL row is created, both scores are recorded, and the FLOWING row's provenance and fit are unchanged

#### Scenario: Rejected label is not re-suggested
- **WHEN** a track's LYRICAL row has fit 1 and the model scores LYRICAL above threshold
- **THEN** the score is recorded and the row's fit remains 1

#### Scenario: Existing predictions are kept
- **WHEN** classification is run a second time without re-scoring every track
- **THEN** rows created by the first run are unchanged, and only labels the track has no row for are added as suggestions

#### Scenario: No trained model
- **WHEN** classification is run but no trained model exists
- **THEN** an error states that there is no trained model yet

#### Scenario: Missing feature records
- **WHEN** classification is run and some tracks have no computed feature record
- **THEN** an actionable error directs the user to run the analysis pass, and those tracks are not classified against substituted feature values

#### Scenario: Track missing an embedding
- **WHEN** classification is run and some tracks lack embeddings at the current version
- **THEN** those tracks are not scored, the number skipped is reported as not yet listened to, and every other track is classified
