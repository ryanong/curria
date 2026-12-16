## MODIFIED Requirements

### Requirement: Scores recorded per model
The classifier's score for a (track, label) pair MUST be stored keyed by the model that produced it, for every pair the model scored, whether or not the score clears the label's threshold. Each score MUST record whether the model was ready for the label when it scored it. Scores from earlier models MUST be kept when a later model scores the same pair, except that a background update's model and its scores MUST be replaced by those of the next background update.

#### Scenario: Below-threshold score kept
- **WHEN** model 7 scores a track 0.12 for LYRICAL and the LYRICAL threshold is 0.5
- **THEN** a score of 0.12 for model 7 is stored, and no LYRICAL row is created

#### Scenario: Retrain keeps earlier scores
- **WHEN** model 3 and then model 7 score the same track for LYRICAL, both trained with `curria train`
- **THEN** both scores are stored, each with its model id

#### Scenario: Background updates do not pile up
- **WHEN** twenty background updates run after model 7 was trained with `curria train`
- **THEN** scores are stored for model 7 and for the latest background update only
