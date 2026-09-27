## MODIFIED Requirements

### Requirement: Candidate suggestion independent of model readiness
The system MUST be able to suggest unlabeled tracks for a given label using similarity to that label's existing labeled examples. This suggestion path MUST NOT require the label to be ready, and MUST NOT require a trained classifier.

Tracks may carry several labels, so a track is a candidate for a label when it does not carry that label manually. Tracks already manually labeled with the requested label MUST NOT be suggested; tracks manually labeled only with other labels MUST remain candidates. Predicted labels MUST NOT affect whether a track is a candidate: a track the model has predicted the label for remains a candidate until the user labels it.

#### Scenario: Suggestions for an unready label
- **WHEN** candidates are requested for a label whose readiness verdict is "not ready"
- **THEN** ranked candidate tracks are returned, so that the gate cannot prevent the user from obtaining the labels needed to clear it

#### Scenario: Suggestions without a trained model
- **WHEN** candidates are requested and no trained model exists
- **THEN** ranked candidate tracks are returned based on embedding similarity to existing labeled examples

#### Scenario: Tracks already carrying the label are not suggested
- **WHEN** candidates are requested for LYRICAL and some tracks already carry a manual LYRICAL label
- **THEN** none of those tracks appear among the candidates

#### Scenario: Tracks with other labels remain candidates
- **WHEN** candidates are requested for LYRICAL and a track carries only the manual label FLOWING
- **THEN** the track is eligible and ranked by similarity like any other candidate

#### Scenario: Predicted tracks remain candidates
- **WHEN** candidates are requested for LYRICAL after `curria classify` has stored LYRICAL predictions for tracks that do not carry LYRICAL manually
- **THEN** those tracks are still eligible candidates and are ranked by similarity like any other unlabeled track
