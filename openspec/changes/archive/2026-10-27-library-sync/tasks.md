## 1. Spikes (before committing to Rekordbox details)

- [x] 1.1 Spike rbox 0.2.0 against a copy of a real `master.db`: read playlist tree, read contents, add a song, create a playlist and folder, reopen in Rekordbox and confirm nothing else changed
- [x] 1.2 Spike whether rbox exposes smart-playlist membership or only rules (answers design Q3)
- [x] 1.3 Record the Q1 license decision in design.md (GPL accepted; `rekordbox` feature on by default)

## 2. Schema migration

- [x] 2.1 Add `home`, `training_playlists` and `playlist_members` tables
- [x] 2.2 Add `tracks.home_track_id` (unique) and `tracks.present_in_home` (default 1)
- [x] 2.3 Rebuild `label_events` with a nullable `fit` and `'sync'` in the `source` check, preserving rows; test it against a database with events from every existing source
- [x] 2.4 Make `fits_as_of` ignore withdrawal events (NULL fit) and test that `training_set(as_of)` reproduces sets from before and after a withdrawal

## 3. Home adapter seam

- [x] 3.1 Add `catalog/home` with the `HomeLibrary` trait, `HomeKind`, `HomeTrack`, `PlaylistNode` (Folder/Playlist/Smart), `WriteReadiness`
- [x] 3.2 Move the tag reader out of `catalog/import.rs` into a module the playlist-file adapter uses
- [x] 3.3 Add `WriteToHome` use case: readiness check → backup → writes → report; refuses blocked/unsupported writes and writes to smart playlists before touching the home

## 4. Playlist-file adapter

- [x] 4.1 Read tracks from the music directory with tags; `home_track_id` = normalized home-relative path
- [x] 4.2 Read the playlist tree: subdirectories as folders, `.m3u8`/`.m3u` as playlists, relative and absolute entries resolved, missing files reported as skips
- [x] 4.3 `add_to_playlist`: re-read, append one entry in the file's path style (plus `#EXTINF` when extended), temp-file + rename; preserves all existing lines
- [x] 4.4 `create_playlist` (new `.m3u8`) and folder creation (subdirectory)
- [x] 4.5 `write_readiness`: Ready when the playlist directory is writable, else Blocked

## 5. Rekordbox adapter (feature `rekordbox`)

- [x] 5.1 Add `rbox = "=0.2.0"` behind the `rekordbox` feature
- [x] 5.2 Read tracks (content ID, path, metadata incl. Rekordbox BPM/key as tag-derived) and skip entries with no local file as cloud-only
- [x] 5.3 Read playlist tree with folders and smart flag
- [x] 5.4 `write_readiness` via rbox's running check → Blocked("Close Rekordbox")
- [x] 5.5 Backup `master.db` to the Curria data dir before each batch, keep the last 10, abort writes on backup failure
- [x] 5.6 `add_to_playlist`, `create_playlist`, `create_playlist_folder` through rbox only; test against a fixture `master.db` copy

## 6. Sync

- [x] 6.1 `ChooseHome` use case storing kind and location; replacing a home re-resolves tracks on next sync
- [x] 6.2 `CatalogRepository::sync_track`: match by `home_track_id`, then by path, else insert; update path on ID match
- [x] 6.3 Mark tracks missing from the home absent and restore returning ones; filter absent tracks out of `audio_sources`, training, candidates, search and list
- [x] 6.4 `SyncLibrary` use case returning `SyncReport` (added, updated, absent, skipped with reasons, cloud-only, playlists read, training-playlist changes, conflicts, orphans); fails when no home is chosen

## 7. Training playlists

- [x] 7.1 `MarkTrainingPlaylist`: refuse folders and name/playlist collisions; return `NeedsDecision` when the label has positives outside the playlist, with add-to-playlist or withdraw resolutions
- [x] 7.2 `UnmarkTrainingPlaylist`: withdraw membership-held positives and remove the link
- [x] 7.3 Membership reconcile in sync following the design D5 table (seed, raise suggestion, keep positive, report negative conflict, withdraw on leave); store the `playlist_members` snapshot
- [x] 7.4 Orphan handling when a training playlist disappears from the home; renames in the home leave the label unchanged
- [x] 7.5 Readiness shows per label whether its examples changed since the model in use was trained

## 8. Remove the importers and folder/CSV labels

- [x] 8.1 Delete Rekordbox XML, Traktor NML, iTunes XML parsers and the directory-scan import source; delete `ImportLibrary`/`ImportSource`
- [x] 8.2 Delete `TrainingLabels::{Csv, Folders}`; training uses stored fits only
- [x] 8.3 Update crate-root exports and `Library` accessors (design D9)

## 9. CLI

- [x] 9.1 `curria home set|show`
- [x] 9.2 `curria sync` presenting `SyncReport`
- [x] 9.3 `curria playlists [--training]`, `curria train-on <playlist> [--as <label>]`, `curria train-off <label>`, including the NeedsDecision prompt
- [x] 9.4 Remove `curria import` and `train --labels`/folder argument
- [x] 9.5 `curria playlists from-folders <dir>`: write one `.m3u8` per label subdirectory into the playlist-file home's playlist directory

## 10. Verification

- [x] 10.1 Integration test: playlist-file home end to end (choose home → sync → mark training playlist → train → edit `.m3u8` → re-sync withdraws/seeds → add_to_playlist writes)
- [x] 10.2 Integration test: Rekordbox fixture sync and write round trip (feature-gated)
- [ ] 10.3 Manually open a Rekordbox library written by Curria in real Rekordbox and confirm the playlists and nothing else changed
- [x] 10.4 Run `cargo test` with and without `--features rekordbox`; `openspec validate library-sync --strict`
