## 1. Library: watched folders

- [x] 1.1 Migration creating `watched_folders`, registered in `src/infra/migrations/mod.rs`
- [x] 1.2 `WatchedFolders` repository: add, remove, list (path, song count)
- [x] 1.3 Read a folder into `HomeTrack`s keyed `folder:<path>`, reusing `audio_files_under` and `read_file_tags`; skip paths the home snapshot holds
- [x] 1.4 `SyncLibrary`: read folders after the home in the same transaction; run with only folders; skip and report unreadable folders without marking their songs absent
- [x] 1.5 `SyncReport` gains per-folder results (songs read, or not found)
- [x] 1.6 `Library` API: add, remove, list watched folders
- [x] 1.7 Tests: folder read, file already in home, unplugged folder, removed folder, sync with only folders, set playlist leaves out a folder song

## 2. GUI state

- [x] 2.1 Query and job commands for listing, adding and removing folders; adding starts an update
- [x] 2.2 `Sources` state holds folders and whether the side panel shows the home details or the update view
- [x] 2.3 Teaching playlists carry song count and songs joined since the last read

## 3. Sources screen

- [x] 3.1 Home library card: kind, songs, last read, new songs waiting
- [x] 3.2 Also watching list with + Add a source (folder picker) and remove
- [x] 3.3 Teaching playlist rows: song count, tag, added since last read, remove; + Teach a tag from a playlist
- [ ] 3.4 Idle side panel: home details, counts, waiting to write back, write blocker, Update now, Review the new songs, Change home library, Import again
- [x] 3.5 Update view in the side panel while updating or with changes waiting
- [x] 3.6 Remove the create-playlist form
- [x] 3.7 Screenshots at 960×600 and 1440×900 against the Sources and Update artboards

## 4. Check

- [x] 4.1 `cargo test --workspace` with default features and `rekordbox,traktor`
