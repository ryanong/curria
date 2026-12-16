## Context

`Library` is the single entry point for clients. Each use case borrows `&Library` and returns a report. `Library` holds one rusqlite connection, so it is `Send` but not `Sync`. The database runs in WAL mode. `Progress` is a `Sync` trait with `start`, `advance`, `note`, `warn`, `error` and `is_cancelled`, and long-running use cases already honour cancellation. The CLI is the only client today.

gpui (Zed's UI framework) runs a single-threaded `App` on the main thread. State lives in `Entity<T>` values, and views re-render after `cx.notify()`. A foreground executor runs async tasks on the main thread, and a background executor runs `Send` futures elsewhere. gpui-component supplies the widgets: a virtualized `Table`, inputs, lists and a progress bar.

## Goals / Non-Goals

**Goals:**
- A desktop client that drives the interactive loop: browse, search, inspect predictions, label, and mark training playlists.
- The UI never blocks on SQLite, model loading or audio decoding.
- Long jobs show progress and can be cancelled.
- No domain logic in the GUI. Anything the GUI needs that the API lacks gets added to the library first.

**Non-Goals:**
- Audio preview (symphonia + cpal); this is planned as a follow-up change.
- Multiple windows, native menus beyond the defaults, and auto-update.
- Windows and Linux packaging. gpui supports them, but they are not verified here.
- Replacing the CLI. Batch jobs remain first-class there.

## Decisions

### 1. Workspace with a separate `curria-gui` package
The root becomes a workspace. `curria` (library + CLI) stays where it is, and `curria-gui/` is a new member that depends on `curria` by path.
*Alternative*: a `gui` feature on the existing package. Rejected because feature-gated dependencies still make `cargo build` resolve gpui, and a mistake in feature unification would leak it into the CLI.

### 2. Two worker threads, each owning a `Library`
```
 main thread (gpui)                       worker threads
 ┌──────────────────────────┐  QueryCmd   ┌─────────────────────────┐
 │ Entity<LibraryState>     │ ──────────▶ │ QueryWorker  (Library 1)│
 │ views: TrackTable,       │             │ list, search, suggest,  │
 │ Predictions, Playlists,  │  JobCmd     │ label, mark/unmark      │
 │ JobBar                   │ ──────────▶ ├─────────────────────────┤
 │                          │             │ JobWorker    (Library 2)│
 │  foreground task drains  │ ◀────────── │ sync, ingest, analyze,  │
 │  Event channel, updates  │   Event     │ train, classify,        │
 │  state, cx.notify()      │             │                         │
 └──────────────────────────┘             └─────────────────────────┘
```
Each worker is a plain `std::thread` that opens its own `Library` and loops over a blocking command receiver. Both send `Event`s on one shared channel, and a gpui foreground task awaits that channel.
*Why two*: with a single worker, a 20-minute ingest would also block search and browsing. WAL lets the query worker read while the job worker writes.
*Alternative*: gpui's background executor per call. Rejected because use cases borrow a `Library` that cannot be shared, so the executor would have to open a connection per call or serialize behind a mutex. Long-lived owners are simpler.

### 3. Commands and events are plain enums owned by `curria-gui`
`QueryCommand`, `JobCommand` and `Event` carry the library's own report types (`Vec<ListedTrack>`, `SearchReport`, `Suggestions`, …). No serde and no DTO layer, because everything stays in one process. The predictions view reads each `ListedTrack`'s labels and latest scores, so no new read use case is needed.

### 4. `ChannelProgress` adapts `Progress` to events
It holds an `Event` sender, a job id and an `Arc<AtomicBool>` cancel flag. `start`, `advance`, `note`, `warn` and `error` become `Event::Job { id, update }`. `is_cancelled` reads the flag, which the UI's Cancel button sets. To keep the UI from being flooded, it sends `advance` updates at most every ~50 ms.

### 5. `LibraryState` entity is the single source of UI truth
It holds the current track list, selection, search results, the selected track's predictions, playlists, and the active job's progress. Views read it and send commands; they never call `Library`. Each query result carries a request id, so a stale result (for example, from an older search) is dropped.

### 6. SQLite busy timeout in `Db::open`
Both workers can write: labelling on one, ingest on the other. A `busy_timeout` of a few seconds makes the second writer wait instead of failing with `SQLITE_BUSY`. This is the only library change. rusqlite already defaults to 5 s but documents that default as subject to change, so `Db::open` sets it explicitly, and a test pins the behaviour.

### 7. Pin gpui and gpui-component exactly
Use `=x.y.z` requirements, with the reason in a comment, matching how rbox is pinned. Upgrades become deliberate changes.

*Outcome*: `curria-gui` depends on `gpui-kit = "=0.8.1"`, the umbrella crate that bundles gpui-component 0.8.1, gpui-base and the icon assets. It pins its own GPUI (`gpui-pre =0.3.10`), so one pin fixes both. GPUI's macOS backend needs Rust newer than 1.96, so `rust-toolchain.toml` pins 1.99.1 for the repo.

### 8. Spike first
Before building views, build a throwaway window with a 5,000-row gpui-component `Table` fed by the query worker's `list_tracks`. It must scroll smoothly, sort by clicking headers, and stay responsive while the job worker runs `ingest`. If it fails, revisit the toolkit before writing more code.

*Outcome (2026-10-28)*: passed. A copy of the real library, padded to 5,055 tracks, scrolled and sorted smoothly, and the window stayed responsive while an ingest job ran on the job worker.

### 9. The query worker keeps one text encoder
`SearchLibrary::run` loads CLAP's text branch on every call, which takes seconds. A new `run_with_encoder` takes an encoder the caller already loaded, and `run` now loads one and delegates to it, so the CLI is unchanged. The query worker loads the encoder on its first search and keeps it.
*Alternative*: cache the encoder inside `Library`. Rejected because it would make `Library` hold a 500 MB model for clients that never search, and add interior mutability to a type that has none.

### 10. Writing to the home is limited to creating a playlist
Creating an empty top-level playlist is the only write v1 makes. It runs on the query worker as a one-write `WriteToHome` batch, so the library's writability check and backup still apply. Adding tracks and creating folders wait for the feature that produces those writes.

## Risks / Trade-offs

- [gpui API churn, few docs] → Pin exact versions, keep gpui code confined to `curria-gui/src/ui/`, and keep the worker and command layer toolkit-agnostic so a later switch is cheap.
- [The first search loads the CLAP text encoder and stalls the query worker for seconds] → Show a busy state per request. Later searches reuse the encoder (decision 9). Optionally warm it on startup.
- [Query worker serializes everything, so a slow `suggest` delays a label] → Acceptable for v1. Add a second read connection if it becomes a problem.
- [Busy timeout hides real lock contention] → Keep the timeout short, and let a timeout error surface as a normal `Event::Error`.
- [Writes from the job worker (sync, classify) leave the query side's view stale] → On `Event::JobFinished`, the state re-issues its current list query.
- [Xcode Metal toolchain needed to build] → Document it in the GUI README. The CLI build is unaffected.

## Open Questions

- Which pinned gpui and gpui-component versions should we use? Pick the latest compatible pair during the spike.
- Should `curria-gui` choose the library location via `Paths` like the CLI, or offer a picker on first run? Default to `Paths` for v1.
