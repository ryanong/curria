## 1. Workspace and library prerequisites

- [x] 1.1 Add a workspace root to `Cargo.toml` with `curria` and a new `curria-gui` member, and confirm `cargo build -p curria` and the existing tests are unchanged
- [x] 1.2 Set a SQLite busy timeout in `Db::open`, with a test where two libraries on one file database write at the same time and both succeed

- [x] 1.3 Add `SearchLibrary::run_with_encoder` so a client can reuse a loaded text encoder, and make `run` delegate to it

## 2. Worker layer (toolkit-agnostic)

- [x] 2.1 Define `QueryCommand`, `JobCommand` and `Event` enums in `curria-gui`, carrying library report types and a request or job id
- [x] 2.2 Implement `QueryWorker`: a thread that owns a `Library` and runs list, search, suggest, label, mark and unmark, sending one `Event` per command and turning errors into `Event::Error`
- [x] 2.3 Implement `ChannelProgress` (throttled `advance`, notes, warnings, and an `Arc<AtomicBool>` cancel flag behind `is_cancelled`)
- [x] 2.4 Implement `JobWorker`: a thread that owns a second `Library` and runs sync, ingest, analyze, train and classify with `ChannelProgress`, ending each job with `Event::JobFinished` or `Event::JobCancelled`
- [x] 2.5 Test the workers without gpui: a label command persists, a cancelled job reports cancelled, and a use-case error arrives as an event while the worker keeps running

## 3. gpui spike (go/no-go)

- [x] 3.1 Add `gpui` and `gpui-component` to `curria-gui` with exact version pins and a comment explaining why
- [x] 3.2 Open a window and spawn a foreground task that drains the `Event` channel into an `Entity<LibraryState>` and calls `cx.notify()`
- [x] 3.3 Render a gpui-component `Table` fed by `list_tracks` over a 5,000-track library, with header-click sorting
- [x] 3.4 Verify smooth scrolling while an ingest job runs on the job worker; record the result and the chosen versions in `design.md`, and stop to revisit the toolkit if it fails

## 4. Browse, search and predictions

- [x] 4.1 Track table columns (title, artist, labels, top prediction and confidence) and a label filter
- [x] 4.2 Search box with pending state, reusing the query worker's text encoder; drop stale results by request id; selecting a hit selects the track
- [x] 4.3 Predictions panel for the selected track: labels with fit, latest score per label, and provisional suggestions styled apart

## 5. Labelling

- [x] 5.1 Label control on the selected track with an optional fit grade; refresh the row from the result
- [x] 5.2 Candidate queue for a chosen label from `suggest_candidates`, advancing to the next candidate on accept or reject

## 6. Training playlists

- [x] 6.1 Playlists panel listing home playlists and their training marks
- [x] 6.2 Mark and unmark actions, showing the reported outcome (including when the playlist already had examples)

## 7. Jobs

- [x] 7.1 Job controls to start sync, ingest, analyze, train and classify
- [x] 7.2 Job bar with a progress bar, latest note, collapsible warnings, and a Cancel button wired to the cancel flag
- [x] 7.3 On job completion, show the report summary and re-issue the current list query

## 8. Errors and polish

- [x] 8.1 Show `Event::Error` as a dismissible notification; typed errors (no model, incompatible model, no labels) get specific messages
- [x] 8.2 Add a `curria-gui` README covering the Xcode Metal toolchain requirement and `cargo run -p curria-gui`
- [x] 8.3 New playlist control in the playlists panel, creating an empty top-level playlist in the home library
