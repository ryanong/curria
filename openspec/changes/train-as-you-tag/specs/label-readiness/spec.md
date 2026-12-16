## ADDED Requirements

### Requirement: Stable held-out group
Whether a track is held out for measurement MUST depend only on the track itself, so that adding, removing or rating other tracks does not move it. Copies of the same song MUST be on the same side, so that no held-out song has a copy in training.

#### Scenario: New song tagged
- **WHEN** one more song is tagged and readiness is measured again
- **THEN** every previously tagged song is on the same side as before

#### Scenario: Copies stay together
- **WHEN** two tagged tracks have the same title and artist
- **THEN** both are held out or both are used for training

### Requirement: Only clear answers measure readiness
A label's recall, precision, threshold, separability and example count MUST be measured only on tracks that are a positive or negative example for it. Partly examples and unrated suggestions MUST NOT count for or against the label.

#### Scenario: Partly does not count as an example
- **WHEN** a label has 45 positive and 10 partly examples and the bar needs 50
- **THEN** its example count is 45 and it is not ready

#### Scenario: Partly is neither right nor wrong
- **WHEN** a held-out track is partly LYRICAL
- **THEN** LYRICAL's recall and precision are the same whatever the model predicts for it

## MODIFIED Requirements

### Requirement: Readiness verdicts persisted
Readiness verdicts and the calibrated thresholds derived from them MUST be stored, keyed by label and by the model they were measured against. Learning-curve evidence MUST be stored with them when it was measured. A verdict measured without a learning curve MUST be reported with the most recent learning-curve findings for that label and the date of those findings.

#### Scenario: Verdict retrievable after training
- **WHEN** a readiness run completes
- **THEN** the verdict, thresholds and any learning-curve evidence are stored and remain retrievable without re-measuring

#### Scenario: Verdict tied to a model
- **WHEN** a new model is trained
- **THEN** verdicts measured against the previous model are distinguishable from verdicts measured against the new one

#### Scenario: Verdict from a background update
- **WHEN** a background update measures STILL without a learning curve
- **THEN** the new verdict is stored, and whether more examples are expected to help is reported from the last full check, with its date
