# Proposal

## Why

Analysis only re-runs when a formula's version changes. After retuning something by hand, or to recover from a bad run, there is no way to measure every song again short of deleting the library. Settings should offer it.

## What Changes

- Settings' Library section gets two buttons, each asking for confirmation first:
  - **Analyze all songs again…**: re-measure tempo, key, intensity and the other computed features for every song (about a second a song).
  - **Listen to all songs again…**: run both listening models on every song again (much longer; hours for a large library).
- Confirming records the request in the library and starts an update. The update treats every song analyzed (or listened to) before the request as needing it again.
- Old results stay in use until each song is redone, so tags, search and sets keep working throughout.
- Every update's progress shows roughly how long its current step has left.
- Stopping the update, or closing the app, keeps the request: the next update picks up with the songs not yet redone, rather than starting over.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `settings-screen`: the Library section offers the two buttons.
- `audio-analysis`: a request to analyze every song again.
- `audio-ingestion`: a request to listen to every song again.
- `sources-screen`: an update shows how long it has left.

## Impact

- A migration adding a table of re-analysis requests (the first since the squash; `schema.sql` regenerated).
- `src/features/analyze_plan.rs` and the embedding ingest plan: include songs whose results are older than the request.
- `Library`: two methods to record a request.
- GUI: two buttons and two confirmations in Settings; they start the update the Sources screen starts.
