## ADDED Requirements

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
