# Design

## Context

- `src/infra/config.rs` only reads `~/.curria/config.toml`, and only has `[readiness]`. `Library` holds the config it was opened with.
- `curria-gui/src/main.rs` opens one `Library` per worker (queries, jobs, update, genre writes), each with its own SQLite connection, in WAL mode.
- Playback (`playback/device_output.rs`) always opens cpal's default output, and reopens it after the device is lost.
- Model files sit in the shared Hugging Face cache (`~/.cache/huggingface/hub` or `$HF_HOME`), plus `~/.curria/models` and `~/.curria/coreml-cache`.
- The Rekordbox home already backs up by copying and keeps 10 (`catalog/home/rekordbox.rs`).

## Goals / Non-Goals

**Goals:** safe backups of a live WAL database, restore and delete without restarting the app, config writes that keep the user's other values.

**Non-Goals:** backing up Rekordbox, Traktor or Music (they have their own backups); backing up model files; scheduled backups.

## Decisions

### Backups use `VACUUM INTO`
`VACUUM INTO '<backups>/library-<timestamp>.db'` writes a consistent, compact copy that includes the WAL, from any open connection, while the app keeps running. A file copy could miss the WAL. The SQLite backup API also works but needs more code for the same result. Backups go to `~/.curria/backups/library/`, beside the existing `apple-music` backups, named so sorting by name sorts by time. Pruning to 10 follows the Rekordbox code.

### Restore and delete copy into the open library
Each worker keeps its own connection, so swapping the file would leave connections writing to a deleted file, and restarting the workers means rebuilding how the app starts. Instead, SQLite's backup API copies a database's pages into the live `library.db` through a fresh connection. Every other connection sees the new contents from its next query, and statements re-prepare themselves after the schema changes.
1. Restore and delete run as jobs, so they never overlap an update, and are refused while a model download runs.
2. `LibraryFiles` takes the safety backup with `VACUUM INTO`.
3. Restore copies the chosen backup to a temporary file and opens it once with `Db::open`, which upgrades an older schema and refuses a newer one. Then it copies the temporary file into the library in one step, so no connection sees half a library. Delete does the same with a fresh, empty library.
4. The GUI reloads its state from the workers. After a delete, the empty library shows the welcome screen.

A failure before the copy leaves the library untouched. The copy waits up to 30 seconds for another connection's write to finish.

Alternative: swap the file and restart the workers. Rejected for the reasons above.

### Config gains a writer that edits in place
Use `toml_edit` to change one key, which keeps the user's comments and other values. Rewriting the whole file through serde would drop them. Add `[sound] output = "<device name>"`; when the key is absent, the system default applies. A `Library` opened from `Paths` re-reads the config file whenever it needs the readiness bar. Every worker's library then picks up a change without being told; the file is tiny. If the file no longer parses, the bar from when the library opened applies.

### Output chosen by name
cpal has no stable device id, so the device is chosen by its name. `DeviceOutput` takes a preferred name: it opens the device with that name if one exists, and otherwise opens the default and reports the fallback. Device changes are already handled by reopening after a loss, which also notices when the preferred device comes back. Choosing an output mid-song reopens the stream at the current position.

### Deleting models removes only pinned repos
Delete only the pinned files themselves inside the hub cache, plus `~/.curria/coreml-cache`. Never delete whole repository folders or the hub cache: Hugging Face's own tools share the same layout, and other revisions there may belong to them. `~/.curria/models` is a leftover of the old export script that no code reads, so it is left alone. The size shown is the total of the pinned files.

### Version and Dev mark
Show `env!("CARGO_PKG_VERSION")`. The release build sets a compile-time flag (an env var in the release workflow, read with `option_env!`), and a build without it shows (Dev). This matches the "Curria Dev" app name `cargo run` uses. Licences come from the same list the README credits, kept in one place in the library.

## Risks / Trade-offs

- [A query is reading while the copy runs] → the copy takes the write lock in one step; readers see either the old library or the new one.
- [Two output devices with the same name] → the first one wins; this is rare on one Mac.
- [Restoring a backup from an older schema] → open runs migrations as usual, so an older backup is upgraded. A backup from a newer app is refused, as opening it would be.
- [Backups grow large with the library] → only 10 are kept, and the list shows their sizes.

## Migration Plan

No schema change. Existing `config.toml` files stay valid; the new `[sound]` section is optional.
