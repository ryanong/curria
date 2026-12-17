## MODIFIED Requirements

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

### Requirement: Create a playlist in the home library
The app MUST let the user create a playlist at the top of the home library by name, as a change that waits for approval. A failed write, for example while Rekordbox is running, MUST be shown as an error.

#### Scenario: Create a playlist
- **WHEN** the user enters `Warm-up`, creates the playlist and approves the change
- **THEN** the home library has an empty playlist named `Warm-up` and the playlist list shows it
