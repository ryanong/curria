# Design

## Context

Sync reads one home into the catalog in a single transaction (`SyncLibrary::apply`). Each track is keyed by `tracks.home_track_id`; tracks not seen are marked `present_in_home = 0`. The playlist-file home already walks a music directory with `audio_files_under` and reads tags with `read_file_tags`.

## Goals / Non-Goals

**Goals:** read songs from folders outside the home; keep one sync and one update; match the Sources design.

**Non-Goals:** watching folders live (file-system events): folders are read on each update, as the home is. Moving or importing files into the DJ app. Writing playlists to a folder.

## Decisions

**Watched-folder tracks share the `tracks` table, keyed `folder:<absolute normalized path>`.** Reusing `sync_track` keeps embeddings, labels and absent/restored handling identical. The prefix cannot collide with a Rekordbox content ID, a Traktor key or a relative playlist-file path. *Alternative:* a separate table. Rejected: every query (search, training, sets) would need a union.

**Folders are read inside the same sync transaction, after the home.** A song in both the home and a folder is resolved by the home: before reading a folder, collect the normalized paths the home snapshot holds and skip those files. It is the same file, not a duplicate song. Copies at different paths stay separate songs, as duplicates are expected.

**Sync without a home still reads folders.** Today sync fails with no home. With watched folders, sync reads whatever sources exist and fails only when there are none. The "choose a home first" error becomes "add a home library or a folder first".

**`present_in_home` keeps its name** and means "present in a source". Renaming the column touches every query for no behaviour change.

**A removed folder marks its songs absent** on the next update rather than deleting them, so labels survive if it is added back.

**Write targets.** Playlist writes already leave out songs without a home ID in the home and report them; folder songs fall out the same way. Genre writes go to the audio file and work unchanged.

**Sources screen state.** The right panel chooses between two views: the update view (while an update runs, or changes wait for approval) and the home view. Both come from state already loaded (`Sources`, `UpdateSteps`, `WaitingChanges`). Folder rows come from a new `list_watched_folders` query returning path, song count and whether the folder can be read now.

**Adding a folder** opens the system folder picker, as Change home library does for a playlist folder, and then starts an update.

## Risks / Trade-offs

- A large folder slows each update. → Reading tags is the same cost the playlist-file home pays today; analysis only runs on new songs.
- A folder on an unplugged drive would mark all its songs absent. → If a folder cannot be read at all, skip it, keep its songs as they were, and show it as "not found" rather than marking songs absent.
- `present_in_home` now means more than its name. → Documented on the column's accessor.

## Migration Plan

New migration creates `watched_folders (id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, added_at TEXT NOT NULL)`. No data changes. Rollback: drop the table; folder tracks become absent on the next sync.
