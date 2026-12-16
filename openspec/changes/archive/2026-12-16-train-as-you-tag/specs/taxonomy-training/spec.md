## REMOVED Requirements

### Requirement: Training set derived from fit
**Reason**: It excludes fit 3, and counts unrated suggestions as negatives, which contradicts label-fit.
**Migration**: Replaced by "Training set derived from ratings". Models trained before this change keep working until the next training run.

## ADDED Requirements

### Requirement: Training set derived from ratings
The training set MUST be derived from label fits as specified by label-fit: fit ≥ 4 positive, fit 3 partly, fit ≤ 2 negative, and rows with no fit excluded for that label. A track MUST be included in training when it has at least one positive, partly or negative example for any label. For a label an included track has no row for, the track MUST be treated as a negative example of that label.

#### Scenario: Explicit negative included
- **WHEN** a track has only a LYRICAL row with fit 1
- **THEN** the track is in the training set as a negative example of LYRICAL

#### Scenario: Track with only a partly fit included
- **WHEN** a track's only row is LYRICAL with fit 3
- **THEN** the track is in the training set as a partly example of LYRICAL

#### Scenario: Unrated suggestion beside a rated label
- **WHEN** a track has a FLOWING row with fit 4 and a `suggested` STILL row with no fit
- **THEN** the track is a positive example of FLOWING and is not an example of STILL

#### Scenario: No row for a label
- **WHEN** a track has a FLOWING row with fit 4 and no STACATO row
- **THEN** the track is a negative example of STACATO
