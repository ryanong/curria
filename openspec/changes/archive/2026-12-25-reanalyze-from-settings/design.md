# Design

## Context

The analysis plan (`AnalyzePlan::new`) includes a song when its features or intensity are missing or at an old version; the ingest plan does the same for embeddings. `plan(true)` (reprocess) redoes everything, but only for that one run: a stopped run would start over next time. `audio_features`, `intensity_curves`, `track_embeddings` and `muq_track_embeddings` each have `created_at`, set when the row is written. The GUI starts an update with `LibraryState::update_library`.

## Goals / Non-Goals

**Goals:**
- Resumable: a stopped run continues where it left off.
- Results usable throughout.

**Non-Goals:**
- Choosing which songs to redo. It is all or nothing.
- Retraining. The next update after listening again retrains as usual if embeddings changed.

## Decisions

**Record a request time, compare with row times.** A new table `reanalysis_requests (kind TEXT PRIMARY KEY CHECK (kind IN ('analysis','listening')), requested_at TEXT NOT NULL)`. Requesting upserts `datetime('now')`. A song needs analysis when its `audio_features.created_at` or `intensity_curves.created_at` is before the analysis request; it needs listening when either embedding row's `created_at` is before the listening request. Rows written afterwards are newer, so a song drops out of the plan once redone, and a stopped run resumes. Alternatives: setting stored versions to 0 (makes classification refuse the old features as incompatible); deleting rows (loses results until redone); a one-shot reprocess flag (restarts from scratch after a stop).

The request is never cleared; once every row is newer, it selects nothing. Times use SQLite's `datetime('now')` on both sides, at one-second resolution: a row written in the same second as the request counts as done, which is harmless because a row cannot be written by a run that has not started.

This relies on every write setting `created_at` to the write time. `INSERT OR REPLACE` does, because it deletes and re-inserts; an `ON CONFLICT DO UPDATE` that leaves `created_at` alone would not. Task 1.2 checks each table.

**Library API.** `Library::request_analysis_again()` and `Library::request_listening_again()`, each recording the request in one statement.

**GUI.** Two outlined buttons beside "Back up now" in the Library card. Each opens the existing confirmation row (`Confirming::AnalyzeAgain`, `Confirming::ListenAgain`) with an estimate: songs × 1 s for analysis; ~10 s per song for listening (no run's speed is recorded yet). Confirming calls the request method on the query worker, then `update_library`. While an update is running the buttons are disabled.

**Time left while running.** Every update's progress shows the time left in its current step: time since the step reported its size, divided by the fraction done, times the fraction left. It appears once the step is at least 2% done and 5 seconds in, so the first wild guesses are not shown. Kept in `RunningJob` with the time the step started; the clock is passed in so tests can control it.

## Risks / Trade-offs

- [Clock moved backwards between request and rows] → Rows would look older and be redone again; acceptable for a manual action.
- [Listening again is hours of work started by one click] → The confirmation names the estimate; the update can be stopped and resumed.
