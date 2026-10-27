## MODIFIED Requirements

### Requirement: Label filter
The search command MUST accept a `--label` flag to restrict results to tracks that belong to a label: tracks whose row for the label has fit ≥ 4, or is a `suggested` row with no fit. Rows with fit ≤ 3 MUST NOT match.

#### Scenario: Search within label
- **WHEN** `curria search "sparse and meditative" --label stillness` is run
- **THEN** only tracks with a stillness fit of 4 or 5, or an unrated stillness suggestion, are searched, ranked by cosine similarity to the query

#### Scenario: Rejected track excluded
- **WHEN** a track's stillness row has fit 1 and `curria search "quiet" --label stillness` is run
- **THEN** the track is not in the results
