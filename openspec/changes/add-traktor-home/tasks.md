# Tasks

## 1. Setup

- [x] 1.1 Add `quick-xml`, `sysinfo` and `uuid` (v4) to `Cargo.toml` and verify `cargo build` succeeds
- [ ] 1.2 Add a small anonymised `collection.nml` fixture under `tests/fixtures/traktor/` with a folder, playlists, a smart list, a streaming entry and a missing file, and verify it opens in Traktor

## 2. Reading

- [x] 2.1 Encode and decode Traktor location keys (`VOLUME` + `DIR` + `FILE` to and from a path), and verify with unit tests for macOS and Windows forms
- [x] 2.2 Implement `TraktorHome::read`, covering tracks, cloud-only and missing-file skips, and the folder, playlist and smart tree, and verify with a test that reads the fixture and gets the expected snapshot

## 3. Writing

- [x] 3.1 Implement the `PLAYLISTS` splice (copy the bytes outside it, rewrite the subtree) and verify with a test that a no-op write leaves the file byte-identical
- [x] 3.2 Implement `add_to_playlist`, `create_playlist` and `create_folder` with UUIDs and recomputed `ENTRIES`/`COUNT`, and verify with tests that reread the result and that the bytes outside `PLAYLISTS` are unchanged
- [x] 3.3 Implement the atomic temp-file and rename replace, and verify with a test that a failed write leaves the original intact
- [x] 3.4 Implement `back_up` (timestamped, newest 10 kept) and verify with a test like the Rekordbox backup test
- [x] 3.5 Implement `write_readiness`: blocked with "Close Traktor" while Traktor runs, unsupported for an untested `NML VERSION`. Verify the version rule with a unit test

## 4. Choosing the home

- [x] 4.1 Add `HomeLocation::Traktor { collection_nml, backup_dir }` with `kind`, `check_exists` and `open`, plus `installed_traktor()` choosing the newest version folder. Verify with tests for several versions and for none installed
- [x] 4.2 Add `home --traktor [COLLECTION_NML]` to the CLI and its display line, and verify `curria home --traktor <fixture>` followed by sync reports the fixture's tracks
- [ ] 4.3 Add "Use Traktor" to the GUI choose-home panel, and verify by choosing it in the running app and seeing the Traktor playlists on Sources

## 5. Integration

- [ ] 5.1 Manual check: create a journey playlist into a copy of a real Traktor collection, open Traktor, and confirm the playlist and its songs are there and the cues and grids are intact

## Workflow follow-up

- Once `add-sources-screen` is archived, add Traktor to its "No home yet" scenario.
