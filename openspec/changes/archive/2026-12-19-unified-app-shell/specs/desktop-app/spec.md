## MODIFIED Requirements

### Requirement: Navigate between areas
The app MUST show a sidebar on every screen with Library and New songs, then the user's sets, personal tags and sound tags each as a list, then Sources. New songs MUST show how many songs wait to be confirmed. Choosing a set or tag MUST open it. The open area MUST be marked. The app MUST open on Library. Moving MUST NOT interrupt running jobs or playback, and returning MUST show the area as it was left.

#### Scenario: Returning to a search
- **WHEN** the user searches in Library, opens a personal tag, and returns
- **THEN** the search and its results are still there

#### Scenario: Open a set from the sidebar
- **WHEN** the user chooses "Sunday Wave" under Sets
- **THEN** the set opens and "Sunday Wave" is marked in the sidebar


### Requirement: Browse tracks in a virtualized table
The app MUST show the library's tracks in a table that renders only visible rows, with at least title, artist, up to two tags, intensity, BPM, key and length. Clicking a column header MUST sort by that column. Clicking a row MUST select the song and show it in the song details panel. The table MUST be filterable by label.

#### Scenario: Large library
- **WHEN** the library holds 5,000 tracks
- **THEN** the table opens with all tracks and scrolls smoothly

#### Scenario: Filter by label
- **WHEN** the user selects a label filter
- **THEN** only tracks carrying that label are listed

#### Scenario: Two tags shown
- **WHEN** a song is FLOWING and partly LYRICAL and STILL is suggested
- **THEN** its row shows FLOWING and LYRICAL

## ADDED Requirements

### Requirement: Collapsible sidebar
The sidebar MUST collapse to icons and expand again, and MUST stay in view while the content scrolls. The choice MUST be kept when the app is reopened.

#### Scenario: Collapse
- **WHEN** the user collapses the sidebar
- **THEN** the content area widens and every destination is still reachable
