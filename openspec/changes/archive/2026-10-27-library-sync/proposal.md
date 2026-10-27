## Why

DJs keep one library app (Rekordbox, Music.app, Traktor, or plain playlist files) as the single source of truth for their files and playlists. Curria today only *imports* one-way from exports and labels tracks through folders or a CSV, so anything a DJ does in Curria never reaches the app they perform from. Curria needs to sit beside that library instead: read from it, train on the playlists the DJ already curates, and write back only the narrow changes the DJ approves.

## What Changes

- Introduce a **home library**: one per Curria library, chosen by the DJ and stored in the database. The home owns files and playlists. Curria owns what it derives from them (embeddings, features, models, label scores, ratings).
- Introduce a `HomeLibrary` adapter seam with read operations (tracks, playlist tree) and narrow write operations (add a track to a playlist, create a playlist or playlist folder), plus a write-readiness check that says whether a write can happen now and why not.
- Ship two adapters in this change:
  - **Playlist files**: a directory of audio plus `.m3u8` playlists, with subdirectories as playlist folders. Tags are read from the audio files.
  - **Rekordbox 6/7**: reads and writes `master.db` through the `rbox` crate. Writes are only allowed while Rekordbox is closed, and `master.db` is backed up first.
- **Sync** replaces import. It reads the home's tracks and playlist tree, upserts tracks, records each track's native home ID next to its path, and reflects removals made in the home.
- The DJ marks home playlists as **training playlists**. Each one is a label, and membership in it is a positive example of that label. Sync seeds and withdraws those examples as membership changes.
- **BREAKING**: remove the iTunes XML importer, the raw tag directory scan as an import source, and the Rekordbox XML importer. The `curria import` command is replaced by `curria sync` and commands to choose a home and training playlists.
- Music.app (iTunesLibrary framework read + scripting write) and Traktor NML adapters are designed for here but delivered as follow-up changes. Suggestion review (approve → write to playlist) and setlist building are separate later changes that use the write operations defined here.

## Capabilities

### New Capabilities
- `library-sync`: choosing a home library, the home adapter contract, sync semantics (upsert, removal, native IDs), write readiness and backup, and the playlist-file and Rekordbox adapters.
- `training-playlists`: marking home playlists as training playlists, how membership becomes label examples, and how membership changes in the home reach those examples.

### Modified Capabilities
- `library-import`: the importer requirements (Rekordbox XML, Traktor NML, iTunes XML, raw tag scan, upsert on re-import) are removed in favour of `library-sync`. The normalized `TrackMetadata` schema and the rule that tag-derived values stay out of model inputs remain.
- `label-history`: events gain a `sync` source, and a withdrawal event carries no fit; as-of reconstruction treats a withdrawal as no fit.
- `taxonomy-training`: label discovery from folder structure and CSV sidecars is no longer the way labels reach a library. Training reads the catalog's stored fits, which training playlists now seed.

## Impact

- **Code**: `catalog/import.rs`, `catalog/import_library.rs`, `catalog/training_labels.rs`, `cli/import.rs`, and `cli/train.rs` are replaced or reduced. A new home/sync module joins the catalog context, the `tracks` table gains home-identity columns, a table records the home and the training playlists, and `label_events.source` gains a `sync` value.
- **Public API**: `ImportLibrary`/`ImportSource` are removed from the crate root, and `SyncLibrary`, home selection and training-playlist use cases are added.
- **Dependencies**: adds `rbox` (pinned). `rbox` is GPL-3.0-only; accepted (see design Q1).
- **Lab/examples**: any harness relying on folder or CSV labels has to move to stored fits or keep a lab-only loader.
- **Users**: existing databases keep their tracks and labels. A DJ chooses a home and syncs once to attach native IDs.
