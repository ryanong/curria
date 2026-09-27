## MODIFIED Requirements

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

### Requirement: Re-classify support
Running `curria classify --all` MUST clear every track's existing predictions and re-classify every track, overwriting previous predictions. Manual labels MUST be preserved, and MUST still suppress a prediction of the same label on the same track.

#### Scenario: Re-classify after retraining
- **WHEN** the model is retrained and `curria classify --all` is run
- **THEN** all predicted labels are replaced with the new model's predictions

#### Scenario: Re-classify leaves manual labels alone
- **WHEN** `curria classify --all` is run and a track carries the manual label STILL
- **THEN** the track's STILL manual label is unchanged, no STILL prediction is stored for it, and predictions for its other labels are replaced
