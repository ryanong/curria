# desktop-app Specification

## Purpose
Define the desktop client: browsing, searching and labelling tracks, marking
training playlists, and running long jobs, in a window that stays responsive
while the library works.

## Requirements

### Requirement: The desktop app builds apart from the library
The GUI MUST be built as its own binary in a separate workspace package that depends on the `curria` library crate. Building the library MUST NOT compile the GUI toolkit.

#### Scenario: Library build excludes the GUI toolkit
- **WHEN** `cargo build -p curria` is run
- **THEN** gpui and gpui-component are not compiled

### Requirement: The UI stays responsive while use cases run
Use cases MUST run on worker threads, never on the UI thread. Fast operations (list, search, suggest, label, mark and unmark) and long-running operations (sync, ingest, analyze, train, classify) MUST run on separate workers, so a long-running job does not delay browsing or labelling.

#### Scenario: Browsing during ingest
- **WHEN** an ingest job is running and the user scrolls the track table and runs a search
- **THEN** the table scrolls without stalling and the search results appear without waiting for ingest to finish

#### Scenario: Slow query shows a busy state
- **WHEN** a search is waiting for its result
- **THEN** the search area shows that a result is pending, and the rest of the window stays interactive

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
The app MUST let the user enter a free-text query and show ranked semantic search hits. It MUST show what the query looked for and, for each unwanted term, whether it lowered a sound or excluded a tag. Each hit MUST show how alike it is, and the song details MUST give the full reason it matched. Selecting a hit MUST select that track. Once the app is ready to search by sound, it MUST do so after a short pause in typing, and at once on Return, with the same results.

#### Scenario: Search results replace a stale query
- **WHEN** the user types a second query before the first query's results arrive
- **THEN** only the second query's results are shown

#### Scenario: Unwanted term shown
- **WHEN** the user searches "warm tribal drums -vocal"
- **THEN** the app shows it looked for "warm tribal drums" and that songs with vocals rank lower

#### Scenario: Reason per hit
- **WHEN** the user searches "warm drums -vocals", where "tribal drums" and "vocals" are saved sound tags, and the user selects a hit that has "tribal drums"
- **THEN** its row says how alike it is, and the song details say that too, that it has tribal drums and no vocals, and its tempo and key where they are known

#### Scenario: Typing and Return agree
- **WHEN** the user types "sunday drums", waits for the sound results, then presses Return
- **THEN** the same names and sound results are listed

### Requirement: Inspect a track's predictions
A track's tags MUST be visible in the track table where they fit. Its tags and its unrated suggestions MUST be visible in the song details. Partly tags MUST be shown as partly. Suggestions MUST be visually distinct from tags the user has rated.

#### Scenario: Provisional suggestion
- **WHEN** a track has an unrated label from a model that was not ready for it
- **THEN** that label is shown as a question, apart from confirmed labels

### Requirement: Label tracks
The app MUST let the user label the selected track and optionally grade its fit. A successful label MUST be reflected in the table without restarting the app.

#### Scenario: Label a track
- **WHEN** the user applies label `deep-house` with fit 3 to the selected track
- **THEN** the label is persisted and the track's row shows `deep-house`

### Requirement: Work through suggested candidates
For a chosen label, the app MUST show the candidates suggested for labelling and let the user answer Yes, Partly or No, or skip, for each one in turn.

#### Scenario: Labelling queue advances
- **WHEN** the user labels the current candidate
- **THEN** the next candidate becomes current

### Requirement: Mark and unmark training playlists
The app MUST list the home library's playlists and let the user mark a playlist as a training playlist for a label, or unmark it. It MUST show the outcome the library reports, including when the playlist already had examples.

#### Scenario: Mark a playlist
- **WHEN** the user marks a home playlist as training for `techno`
- **THEN** the playlist is shown as a training playlist for `techno`

### Requirement: Create a playlist in the home library
The app MUST let the user create a playlist at the top of the home library by name, as a change that waits for approval. A failed write, for example while Rekordbox is running, MUST be shown as an error.

#### Scenario: Create a playlist
- **WHEN** the user enters `Warm-up`, creates the playlist and approves the change
- **THEN** the home library has an empty playlist named `Warm-up` and the playlist list shows it

### Requirement: Run long jobs with progress and cancellation
The app MUST let the user bring the library up to date as one update covering sync, ingest, analyze, train and classify. While it runs, it MUST show its progress, its latest note, and its warnings. A Cancel control MUST request cancellation through the job's progress reporter. When it finishes, the app MUST show its report and refresh the track table.

#### Scenario: Progress during ingest
- **WHEN** ingest is running
- **THEN** a progress bar advances as tracks complete

#### Scenario: Cancel ingest
- **WHEN** the user presses Cancel during ingest
- **THEN** ingest stops after the tracks in flight, and the app shows the job as cancelled

#### Scenario: Table refreshes after a job
- **WHEN** a classify job finishes
- **THEN** the track table shows the new predictions without user action

### Requirement: Errors are shown, not fatal
An error from any use case MUST be shown to the user, and MUST NOT close the window or stop either worker.

#### Scenario: Train without labels
- **WHEN** the user starts training with no labeled tracks
- **THEN** the app shows that no labeled tracks are available, and remains usable

### Requirement: Navigate between areas
The app MUST show a sidebar on every screen with a box to find sets and tags, then Library and New songs, then the user's sets in their folders, personal tags and sound tags each as a list, then Sources, then Settings. While a folder is shown on its own, only the box and that folder MUST be shown. New songs MUST show how many songs wait to be confirmed, set apart from other counts. Library MUST show how many songs the library has, and each personal tag and saved sound tag MUST show how many songs it has. The Sets, Personal tags and Sound tags headings MUST each offer a way to make a new one of their kind, and Sets a new folder too. Choosing a set or tag MUST open it. The open area MUST be marked. The app MUST open on Library. Moving MUST NOT interrupt running jobs or playback, and returning MUST show the area as it was left.

#### Scenario: Returning to a search
- **WHEN** the user searches in Library, opens a personal tag, and returns
- **THEN** the search and its results are still there

#### Scenario: Open a set from the sidebar
- **WHEN** the user chooses "Sunday Wave" under Sets
- **THEN** the set opens and "Sunday Wave" is marked in the sidebar

#### Scenario: Open Settings
- **WHEN** the user chooses Settings at the bottom of the sidebar
- **THEN** the Settings screen opens and Settings is marked in the sidebar

#### Scenario: Tag sizes
- **WHEN** 412 songs carry FLOWING, fully or partly
- **THEN** the sidebar shows 412 beside FLOWING

#### Scenario: New tag from the sidebar
- **WHEN** the user chooses the `+` beside Personal tags
- **THEN** the personal tags open on making a new tag

#### Scenario: New folder from the sidebar
- **WHEN** the user chooses New folder beside Sets and types "Gigs"
- **THEN** the folder Gigs is listed under Sets

### Requirement: Collapsible sidebar
The sidebar MUST collapse to icons and expand again, and MUST stay in view while the content scrolls. The choice MUST be kept when the app is reopened.

#### Scenario: Collapse
- **WHEN** the user collapses the sidebar
- **THEN** the content area widens and every destination is still reachable

#### Scenario: Folder while collapsed
- **WHEN** the sidebar is collapsed and the user chooses a folder's icon
- **THEN** the sidebar stays collapsed and shows that folder's contents as icons, under a back arrow

### Requirement: Search by sound is ready early
When the model files are on the computer, the app MUST get ready to search by sound as it starts, without waiting for a search. When they are missing, it MUST do so once they are downloaded. Typing MUST NOT start a download. Words typed before the app is ready MUST be searched by sound once it is.

#### Scenario: First search
- **WHEN** the app has started with its model files present, and the user makes the first search
- **THEN** the search does not wait for a model to load

#### Scenario: Words typed too early
- **WHEN** the user types "warm drums" while the app is still getting ready
- **THEN** names are listed at once, and the sound results follow without another key

#### Scenario: Models still downloading
- **WHEN** the user types while model files are downloading
- **THEN** names are listed, and the app says to press Return to search by sound
