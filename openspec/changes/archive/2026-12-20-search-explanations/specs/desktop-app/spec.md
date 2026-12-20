## MODIFIED Requirements

### Requirement: Search the library
The app MUST let the user enter a free-text query and show ranked semantic search hits. It MUST show what the query looked for and, for each unwanted term, whether it lowered a sound or excluded a tag. Each hit MUST show a short reason it matched. Selecting a hit MUST select that track.

#### Scenario: Search results replace a stale query
- **WHEN** the user types a second query before the first query's results arrive
- **THEN** only the second query's results are shown

#### Scenario: Unwanted term shown
- **WHEN** the user searches "warm tribal drums -vocal"
- **THEN** the app shows it looked for "warm tribal drums" and that songs with vocals rank lower

#### Scenario: Reason per hit
- **WHEN** the user searches "warm drums -vocals", where "tribal drums" and "vocals" are saved sound tags, and a hit has "tribal drums"
- **THEN** its row says in a few words how alike it is, that it has tribal drums and no vocals, and its tempo and key where they are known
