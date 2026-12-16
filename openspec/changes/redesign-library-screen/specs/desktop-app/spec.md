## ADDED Requirements

### Requirement: Navigate between areas
The app MUST let the user move between Library, New songs, Tags and Sources, MUST show which one is open, and MUST open on Library. Moving MUST NOT interrupt running jobs or playback, and returning MUST show the area as it was left.

#### Scenario: Returning to a search
- **WHEN** the user searches in Library, opens Tags, and returns
- **THEN** the search and its results are still there

## MODIFIED Requirements

### Requirement: Browse tracks in a virtualized table
The app MUST show the library's tracks in a table that renders only visible rows, with at least title, artist, tags, unrated suggestion, intensity, key and length. Clicking a column header MUST sort by that column. The table MUST be filterable by label.

#### Scenario: Large library
- **WHEN** the library holds 5,000 tracks
- **THEN** the table opens with all tracks and scrolls smoothly

#### Scenario: Filter by label
- **WHEN** the user selects a label filter
- **THEN** only tracks carrying that label are listed

### Requirement: Inspect a track's predictions
A track's tags and its unrated suggestions MUST be visible in the track table and, while it is playing, in the player. Partly tags MUST be shown as partly. Suggestions MUST be visually distinct from tags the user has rated.

#### Scenario: Provisional suggestion
- **WHEN** a track has an unrated label from a model that was not ready for it
- **THEN** that label is shown as a question, apart from confirmed labels
