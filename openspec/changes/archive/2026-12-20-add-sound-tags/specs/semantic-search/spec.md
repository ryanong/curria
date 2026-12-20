## MODIFIED Requirements

### Requirement: Label filter
The search command MUST accept a `--label` flag to restrict results to tracks that belong to a label, fully or partly: tracks whose row for the label has fit ≥ 3, or is a `suggested` row with no fit. Rows with fit ≤ 2 MUST NOT match. Results MUST show which tracks belong only partly. When the flag names a sound tag, ignoring case, results MUST be restricted to the tracks that have that sound tag.

#### Scenario: Search within label
- **WHEN** `curria search "sparse and meditative" --label stillness` is run
- **THEN** only tracks with a stillness fit of 3, 4 or 5, or an unrated stillness suggestion, are searched, ranked by cosine similarity to the query

#### Scenario: Partly shown as partly
- **WHEN** a track with stillness fit 3 is in the results of a search with `--label stillness`
- **THEN** it is shown as partly stillness

#### Scenario: Rejected track excluded
- **WHEN** a track's stillness row has fit 1 and `curria search "quiet" --label stillness` is run
- **THEN** the track is not in the results

#### Scenario: Search within a sound tag
- **WHEN** "tribal drums" is a saved sound tag and `curria search "warm and slow" --label "tribal drums"` is run
- **THEN** only tracks that have the tribal drums sound tag are searched

### Requirement: Unwanted tags are excluded
An unwanted term that equals a tag name, ignoring case, MUST exclude every track whose fit for that tag is 4 or 5. Tracks with only an unrated suggestion for the tag MUST stay. An unwanted term that equals a saved sound tag's name, ignoring case, MUST exclude every track that has that sound tag. A query whose only terms are unwanted tags MUST fail with a message asking for a description of the wanted sound.

#### Scenario: Exclude a tag
- **WHEN** `curria search "slow warm piano -still"` is run and the library has a STILL tag
- **THEN** no track with a STILL fit of 4 or 5 is in the results

#### Scenario: Suggestion does not exclude
- **WHEN** a track has only an unrated STILL suggestion
- **THEN** it can still appear in the results

#### Scenario: Nothing to rank by
- **WHEN** the query is `-STILL`
- **THEN** search fails and asks for a description of the wanted sound

#### Scenario: Exclude a sound tag
- **WHEN** "tribal drums" is a saved sound tag and `curria search "deep and warm -\"tribal drums\""` is run
- **THEN** no track with the tribal drums sound tag is in the results

#### Scenario: Unsaved vocabulary term stays a sound
- **WHEN** "piano" is in the vocabulary but not saved as a sound tag, and the query contains `-piano`
- **THEN** tracks like piano rank lower and none are removed
