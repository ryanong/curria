# label-fit Specification

## Purpose
Define how a track's relationship to a label is stored: one row per track and
label, how the pair came to exist (seeded, suggested, assigned), the user's
1–5 fit and what each level means for training, and how seeding, assigning
and reviewing set it.

## Requirements

### Requirement: One label row per track and label
The catalog MUST hold at most one label row for each (track, label) pair. A row MUST record its provenance and MAY record a fit. The user's judgment and the model's score MUST NOT be stored as separate rows for the same pair.

#### Scenario: Suggested label later rated
- **WHEN** the model suggests LYRICAL for a track and the user then rates that track's LYRICAL fit 5
- **THEN** the track has exactly one LYRICAL row, with provenance `suggested` and fit 5

### Requirement: Label provenance
Every label row MUST carry exactly one provenance that records how the pair came to exist, and the provenance MUST NOT change after the row is created:
- `original`: seeded when the label was first generated.
- `suggested`: proposed by the classifier.
- `assigned`: added by the user without a suggestion.

#### Scenario: Provenance survives review
- **WHEN** a `suggested` row is rated 1 by the user
- **THEN** its provenance remains `suggested`

#### Scenario: Assigning a label the model already suggested
- **WHEN** the user assigns LYRICAL to a track that already has a `suggested` LYRICAL row
- **THEN** no new row is created, the row keeps provenance `suggested`, and its fit is set to the assigned value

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

### Requirement: Default fit by provenance
A row MUST be created with a fit that depends on its provenance: `original` rows MUST start at 4, `assigned` rows MUST start at 5 unless the user gives another value, and `suggested` rows MUST start with no fit.

#### Scenario: Seeded row
- **WHEN** a label is first generated from a set of tracks
- **THEN** each of those tracks gets an `original` row with fit 4

#### Scenario: Assigned row with default
- **WHEN** the user assigns STILL to a track without giving a fit
- **THEN** the track gets an `assigned` STILL row with fit 5

#### Scenario: Suggested row
- **WHEN** the classifier suggests FLOWING for a track with no FLOWING row
- **THEN** the track gets a `suggested` FLOWING row with no fit

### Requirement: Reviewing sets the fit
Approving or rejecting a label MUST be expressed as setting the row's fit. The system MUST let the user set the fit of any existing row to any value from 1 to 5, and MUST record every change in the label history.

#### Scenario: Approving a suggestion
- **WHEN** the user rates a `suggested` row 5
- **THEN** the row's fit is 5 and a `user` event with fit 5 is recorded

#### Scenario: Rejecting a seeded label
- **WHEN** the user rates an `original` row 1
- **THEN** the row's fit is 1 and the earlier fit of 4 remains in the history

### Requirement: Re-seeding does not overwrite judgments
Seeding a label from a set of tracks MUST create `original` rows only for pairs that have no row. It MUST NOT change the fit or provenance of an existing row.

#### Scenario: Training CSV re-imported after review
- **WHEN** the user has rated a seeded LYRICAL row 2 and the same labels CSV is imported again
- **THEN** the row's fit remains 2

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

### Requirement: Existing labels migrated
Opening a database whose labels predate this change MUST convert them. Each `manual` label MUST become an `original` row with fit 4, recorded as a `migration` event dated at the label's original `created_at`. Each `predicted` label MUST become a `suggested` row with no fit, and its confidence MUST be recorded as a score for the model that was latest at migration time, carrying its provisional marker. Where a pair had both a manual and a predicted label, the manual one MUST determine the row and the prediction MUST be kept only as a score.

#### Scenario: Manual label migrated
- **WHEN** a database with a manual FLOWING label created on 2026-03-01 is opened
- **THEN** the track has an `original` FLOWING row with fit 4 and one `migration` event dated 2026-03-01

#### Scenario: Prediction migrated
- **WHEN** a database with a predicted STILL label at confidence 0.82 is opened
- **THEN** the track has a `suggested` STILL row with no fit and a STILL score of 0.82

### Requirement: Withdraw a rating
The user MUST be able to undo a rating. Undoing MUST put the pair back as it was before that rating: its earlier fit, an unrated suggestion, or no row. It MUST be recorded in the label history, and the undone rating MUST NOT train.

#### Scenario: Answered suggestion undone
- **WHEN** the user answers Yes to a STILL suggestion and undoes it
- **THEN** STILL is an unrated suggestion on that track again, and the history holds both the answer and its withdrawal

#### Scenario: Changed rating undone
- **WHEN** the user changes a fit of 4 to 1 and undoes it
- **THEN** the fit is 4

#### Scenario: Added tag undone
- **WHEN** the user adds LYRICAL to a track that had no LYRICAL row and undoes it
- **THEN** the track has no LYRICAL row
