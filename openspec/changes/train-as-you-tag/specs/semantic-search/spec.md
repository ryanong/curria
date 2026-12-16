## MODIFIED Requirements

### Requirement: Label filter
The search command MUST accept a `--label` flag to restrict results to tracks that belong to a label, fully or partly: tracks whose row for the label has fit ≥ 3, or is a `suggested` row with no fit. Rows with fit ≤ 2 MUST NOT match. Results MUST show which tracks belong only partly.

#### Scenario: Search within label
- **WHEN** `curria search "sparse and meditative" --label stillness` is run
- **THEN** only tracks with a stillness fit of 3, 4 or 5, or an unrated stillness suggestion, are searched, ranked by cosine similarity to the query

#### Scenario: Partly shown as partly
- **WHEN** a track with stillness fit 3 is in the results of a search with `--label stillness`
- **THEN** it is shown as partly stillness

#### Scenario: Rejected track excluded
- **WHEN** a track's stillness row has fit 1 and `curria search "quiet" --label stillness` is run
- **THEN** the track is not in the results
