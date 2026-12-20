# Tasks

## 1. Spike

- [x] 1.1 Add `examples/apple_music_probe.rs` that loads the Music library through `objc2-itunes-library` from `cargo run` and prints song, playlist, cloud-only and protected counts; verify it prints non-zero songs on this Mac without signing
- [x] 1.2 Extend the probe to add one song to a scratch playlist with `osascript -l JavaScript` by persistent IDs; verify the song appears in Music and note which app the Automation prompt names
- [x] 1.3 Record the spike's findings in design.md (D1/D3 confirmed, or switch D1 to JXA reading) and verify `openspec validate add-apple-music-home` passes

## 2. Dependencies and location

- [x] 2.1 Add `objc2`, `objc2-foundation` and `objc2-itunes-library` as macOS-only target dependencies; verify `cargo build` succeeds
- [x] 2.2 Add `HomeLocation::AppleMusic { backup_dir }` with a constructor that defaults `backup_dir` to `backups/apple-music`, and make opening it off macOS fail with "Apple Music homes need macOS"; verify with a serde round-trip test and a non-macOS refusal test

## 3. Reading

- [x] 3.1 Add `apple_music/library_reader.rs` that turns framework items and playlists into plain structs (persistent ID, path, genre, cloud, protected, media kind; playlist parent, folder, smart, distinguished kind); verify by running the probe through it
- [x] 3.2 Map those structs to a `HomeSnapshot`: songs only, `CloudOnly` without a location, built-in and master playlists dropped, smart playlists marked; verify with unit tests on hand-built structs (no framework)
- [x] 3.3 Add `SkipReason::Protected` and `UnreadableReason::Protected`, mapped for `.m4p` and DRM-flagged items in every home, and show it in the sync report and on Sources; verify with tests for the mapping and the report text
- [x] 3.4 Make the Apple Music cloud-only message tell the user to download the song in Music; verify with a report test
- [x] 3.5 Reload the library on every `read`; verify a sync after a write in the probe sees the new membership

## 4. Writing

- [x] 4.1 Add a JXA runner that passes IDs as arguments and turns error -1743 into the blocked reason; verify the argument building and error mapping with unit tests
- [ ] 4.2 Implement `write_readiness` from the Automation probe; verify manually by revoking Curria's Music permission in System Settings and seeing "Allow Curria to control Music in System Settings"
- [x] 4.3 Implement `add_to_playlist` / `add_all_to_playlist` (one script per batch), `create_playlist`, `create_folder` and `set_genre`; verify against a scratch playlist and folder in Music via an `#[ignore]` integration test
- [x] 4.4 Back up an existing playlist's membership as JSON before its first change in a batch, keep the last 10, and refuse the write if the backup fails; verify with unit tests on the backup writer and the refusal
- [x] 4.5 Add a test that writing a genre to a purchased `.m4a` keeps its `apID` and `ownr` atoms; verify it passes

## 5. Choosing the home

- [x] 5.1 Add `apple_music_found` to `LibraryStanding`; verify with a test that it is false off macOS
- [ ] 5.2 Offer Apple Music in the choose-home panel (`curria-gui/src/ui/welcome.rs` and Sources) only when found; verify by running the GUI on this Mac and choosing it, then syncing
- [ ] 5.3 Add `NSAppleEventsUsageDescription` to the GUI bundle's Info.plist; verify the system prompt shows that text on first write

## 6. Integration

- [ ] 6.1 On this Mac, choose Apple Music, sync, mark a playlist for training, approve a suggestion into an existing playlist and a genre change; verify both appear in Music, a backup JSON exists, and the sync report counts cloud-only and protected songs
