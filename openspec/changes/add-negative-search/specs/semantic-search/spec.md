## ADDED Requirements

### Requirement: Unwanted terms in a query
A query MUST accept unwanted terms, each a word or double-quoted phrase directly preceded by a minus, where the minus is at the start of the query or follows whitespace. Unwanted terms MUST NOT be part of the text encoded for the wanted words. A minus anywhere else MUST be treated as ordinary text. A query without unwanted terms MUST produce the same ranking and scores as before this requirement.

#### Scenario: Unwanted word
- **WHEN** `curria search "flowing and ethereal -vocals"` is run
- **THEN** the wanted text is "flowing and ethereal" and "vocals" is unwanted

#### Scenario: Unwanted phrase
- **WHEN** the query is `warm piano -"male voice"`
- **THEN** "male voice" is one unwanted term

#### Scenario: Hyphenated word
- **WHEN** the query is `lo-fi beats`
- **THEN** it has no unwanted terms and is encoded as written

#### Scenario: Query starts with an unwanted term
- **WHEN** `curria search "-vocals flowing" --limit 5` is run
- **THEN** "vocals" is unwanted, and the limit still applies

### Requirement: Unwanted sounds rank lower
An unwanted term that is not a tag name MUST lower the rank of tracks in proportion to their similarity to it, relative to the rest of the library. It MUST NOT remove tracks from the results. Its strength MUST NOT depend on the other filters in use. With `--match-section`, similarity to the unwanted term MUST be judged on the whole track. The displayed score MUST remain the similarity to the wanted words.

#### Scenario: Similar match with an unwanted sound
- **WHEN** two tracks match the wanted words equally and one is more similar to the unwanted term
- **THEN** that track ranks below the other

#### Scenario: Filters do not change the strength
- **WHEN** the same query with an unwanted sound is run with and without a filter
- **THEN** the tracks in both results appear in the same relative order

#### Scenario: Only unwanted sounds
- **WHEN** the query is `-vocals`
- **THEN** tracks are ordered from least to most similar to "vocals", with no similarity score displayed

### Requirement: Unwanted tags are excluded
An unwanted term that equals a tag name, ignoring case, MUST exclude every track whose fit for that tag is 4 or 5. Tracks with only an unrated suggestion for the tag MUST stay. A query whose only terms are unwanted tags MUST fail with a message asking for a description of the wanted sound.

#### Scenario: Exclude a tag
- **WHEN** `curria search "slow warm piano -still"` is run and the library has a STILL tag
- **THEN** no track with a STILL fit of 4 or 5 is in the results

#### Scenario: Suggestion does not exclude
- **WHEN** a track has only an unrated STILL suggestion
- **THEN** it can still appear in the results

#### Scenario: Nothing to rank by
- **WHEN** the query is `-STILL`
- **THEN** search fails and asks for a description of the wanted sound

### Requirement: Interpretation of unwanted terms is reported
Search MUST report, for each unwanted term, whether it excluded a tag or lowered a sound, so that a client can show it.

#### Scenario: Both kinds reported
- **WHEN** the query is `ethereal -vocals -STILL`
- **THEN** the report says that tracks like "vocals" rank lower and that tracks tagged STILL are excluded
