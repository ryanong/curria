# Tasks

## 1. Requests in the library

- [x] 1.1 Migration creating `reanalysis_requests`; regenerate `schema.sql` with `UPDATE_SCHEMA=1 cargo test --lib schema_file`; schema tests pass.
- [x] 1.2 Confirm each of the four result tables sets `created_at` to the write time when a row is replaced, fixing any that keep the old time; test per table: rewriting a row moves its `created_at` forward.
- [x] 1.3 `Library::request_analysis_again` and `request_listening_again`; test: requesting twice keeps one row with the later time.

## 2. Plans

- [x] 2.1 The analysis plan includes songs whose features or intensity are older than the analysis request; tests: after a request every song is planned; after half are rewritten only the rest are; with no request nothing extra is planned.
- [x] 2.2 The ingest plan does the same for both embedding tables and the listening request; same three tests.

## 3. Settings

- [x] 3.1 State: `Confirming::AnalyzeAgain` and `Confirming::ListenAgain`, each with its estimate; confirming records the request and starts the update, cancelling changes nothing; state tests for both.
- [x] 3.2 The two buttons in the Library card, disabled while an update runs, and their confirmation rows; screenshot `settings` at 960×600 and 1440×900, with a confirmation open.
- [x] 3.3 The update's progress shows the time left in the current step, from the step's pace so far, once it is far enough along to judge; state tests for the estimate and for none at the start; screenshot of the job bar.

## 4. Finish

- [x] 4.1 `cargo test --workspace` with default features and with `--features=rekordbox,traktor` passes.
- [x] 4.2 On a copy of the library: request analysis again, run the update to completion, and check every `audio_features` and `intensity_curves` row is newer than the request.
