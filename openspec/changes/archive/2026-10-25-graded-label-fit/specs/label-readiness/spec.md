## MODIFIED Requirements

### Requirement: Candidate suggestion independent of model readiness
The system MUST be able to suggest tracks for a given label using similarity to that label's positive examples (fit ≥ 4). This suggestion path MUST NOT require the label to be ready, and MUST NOT require a trained classifier.

Tracks may carry several labels, so a track is a candidate for a label when it has no fit for that label. Tracks with any fit for the requested label, positive or negative, MUST NOT be suggested; tracks with fits only for other labels MUST remain candidates. A `suggested` row with no fit MUST NOT affect whether a track is a candidate: the track remains a candidate until the user rates it.

#### Scenario: Suggestions for an unready label
- **WHEN** candidates are requested for a label whose readiness verdict is "not ready"
- **THEN** ranked candidate tracks are returned, so that the gate cannot prevent the user from obtaining the labels needed to clear it

#### Scenario: Suggestions without a trained model
- **WHEN** candidates are requested and no trained model exists
- **THEN** ranked candidate tracks are returned based on embedding similarity to existing positive examples

#### Scenario: Tracks already carrying the label are not suggested
- **WHEN** candidates are requested for LYRICAL and some tracks have LYRICAL fit 5 and others fit 1
- **THEN** none of those tracks appear among the candidates

#### Scenario: Tracks with other labels remain candidates
- **WHEN** candidates are requested for LYRICAL and a track has only a FLOWING row
- **THEN** the track is eligible and ranked by similarity like any other candidate

#### Scenario: Predicted tracks remain candidates
- **WHEN** candidates are requested for LYRICAL after `curria classify` has created unrated LYRICAL suggestions
- **THEN** those tracks are still eligible candidates and are ranked by similarity like any other candidate
