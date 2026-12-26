# Spec Delta

## MODIFIED Requirements

### Requirement: Browse tracks in a virtualized table
The app MUST show the library's tracks in a table that renders only visible rows, with at least title, artist, up to two of the song's own tags, intensity, BPM, key and length, as far as they fit. Suggested tags MUST NOT be shown in the table or sorted by. Clicking a column header MUST sort by that column. Clicking a row MUST select the song and show it in the song details panel. The table MUST be filterable by label.

#### Scenario: Large library
- **WHEN** the library holds 5,000 tracks
- **THEN** the table opens with all tracks and scrolls smoothly

#### Scenario: Filter by label
- **WHEN** the user selects a label filter
- **THEN** only tracks carrying that label are listed

#### Scenario: Two tags shown
- **WHEN** a song is FLOWING and partly LYRICAL and STILL is suggested
- **THEN** its row shows FLOWING and LYRICAL

#### Scenario: A suggested tag
- **WHEN** a song is FLOWING and STILL is suggested
- **THEN** its row shows only FLOWING

### Requirement: Search the library
The app MUST let the user enter a free-text query and show ranked semantic search hits. It MUST show what the query looked for and, for each unwanted term, whether it lowered a sound or excluded a tag. Each hit MUST show how alike it is, and the song details MUST give the full reason it matched. Selecting a hit MUST select that track.

#### Scenario: Search results replace a stale query
- **WHEN** the user types a second query before the first query's results arrive
- **THEN** only the second query's results are shown

#### Scenario: Unwanted term shown
- **WHEN** the user searches "warm tribal drums -vocal"
- **THEN** the app shows it looked for "warm tribal drums" and that songs with vocals rank lower

#### Scenario: Reason per hit
- **WHEN** the user searches "warm drums -vocals", where "tribal drums" and "vocals" are saved sound tags, and the user selects a hit that has "tribal drums"
- **THEN** its row says how alike it is, and the song details say that too, that it has tribal drums and no vocals, and its tempo and key where they are known

### Requirement: Inspect a track's predictions
A track's tags MUST be visible in the track table where they fit. Its tags and its unrated suggestions MUST be visible in the song details. Partly tags MUST be shown as partly. Suggestions MUST be visually distinct from tags the user has rated.

#### Scenario: Provisional suggestion
- **WHEN** a track has an unrated label from a model that was not ready for it
- **THEN** that label is shown as a question, apart from confirmed labels
