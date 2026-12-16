## MODIFIED Requirements

### Requirement: Fit scale
A row's fit MUST be an integer from 1 to 5, or absent. Each level has one meaning:
- 5: a perfect example of the label.
- 4: belongs to the label, but is not a perfect example.
- 3: partly belongs.
- 2: mostly does not belong.
- 1: does not belong.

Absent means no one has judged the pair. A fit outside 1–5 MUST be rejected with an error. Where a client offers only Yes, Partly and No, they MUST be saved as 5, 3 and 1.

#### Scenario: Out-of-range fit rejected
- **WHEN** the user sets a fit of 6
- **THEN** an error is returned and the row is unchanged

#### Scenario: Partly saved
- **WHEN** the user answers Partly for LYRICAL on a track
- **THEN** the track's LYRICAL fit is 3 and a `user` event with fit 3 is recorded

## REMOVED Requirements

### Requirement: Fit determines training role
**Reason**: It excludes fit 3 from training. Fit 3 now means partly, and teaches the model halfway.
**Migration**: Replaced by "Fit sets the training role". No stored rating changes.

## ADDED Requirements

### Requirement: Fit sets the training role
Training MUST derive each pair's role from its fit: fit ≥ 4 is a positive example, fit 3 is a partly example, fit ≤ 2 is a negative example, and a row with no fit MUST be excluded from the label's training data. A partly example MUST teach the model a target halfway between a positive and a negative. Provenance MUST NOT affect the role.

#### Scenario: Rejected suggestion trains as a negative
- **WHEN** a track's `suggested` LYRICAL row has fit 1 and a model is trained
- **THEN** the track is a negative example for LYRICAL

#### Scenario: Partly trains halfway
- **WHEN** a track's LYRICAL row has fit 3 and a model is trained
- **THEN** the track is a partly example for LYRICAL, neither a full positive nor a negative

#### Scenario: Unreviewed suggestion excluded
- **WHEN** a track's LYRICAL row is `suggested` with no fit
- **THEN** the track is not an example of any kind for LYRICAL, even when another of its labels is rated
