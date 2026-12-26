# Design

## Context

Homes implement `HomeLibrary` (`src/catalog/home/mod.rs`): `read`, `write_readiness`, `back_up`, `add_to_playlist`, `create_playlist`, plus genre writes used by approvals. `HomeLocation` (`location.rs`) stores each kind's paths as JSON in the `home` table. The Rekordbox and Traktor homes are files that Curria edits while the DJ app is closed. Apple Music is different: its library is an opaque bundle owned by a running service, read through Apple's iTunesLibrary framework and changed only through Music's scripting interface. The library-sync design (D8) already sketched this adapter; this change delivers it.

## Goals / Non-Goals

**Goals:**
- Read the live library and write to existing playlists without the user exporting anything.
- Keep the trait unchanged: Apple Music must fit the existing seam.

**Non-Goals:**
- Legacy iTunes XML import.
- Apple Music catalogue (streaming) tracks: no local file, so nothing to analyse.
- Removing DRM or downloading purchases for the user.
- Windows "Apple Music" or iTunes for Windows.

## Decisions

### D1. Read through `objc2-itunes-library`
`ITLibrary::libraryWithAPIVersion("1.1")` gives every media item (persistent ID, `location`, genre, `isCloud`, `isDRMProtected`, media kind) and playlist (persistent ID, parent ID, `distinguishedKind`, `kind` folder or smart, items). It works with Music closed and needs no Automation permission.
- Alternative: read everything through AppleScript. Rejected as the main path: it is slow (minutes on a large library) and needs permission just to read. It stays the fallback if the spike (D7) fails.
- Only `mediaKind == Song` items are read; videos, podcasts and audiobooks are ignored, not skipped.
- `location == nil` → `SkipReason::CloudOnly`. `isDRMProtected` or an `.m4p` extension → new `SkipReason::Protected`.
- Playlists with a `distinguishedKind` other than `None` (Library, Music, Purchased, Downloaded, Genius…) and the master playlist are dropped.
- The objc2 calls stay in one `library_reader.rs` that turns the framework's objects into plain Rust structs, so the rest of the adapter and its tests never see `unsafe`.

### D2. Write through `osascript` running JavaScript for Automation
Each write runs `osascript -l JavaScript` with a small script and passes the IDs as arguments (never spliced into script text):
- add: look up the track and the playlist by persistent ID (`whose({persistentID: id})`), then `track.duplicate({to: playlist})`.
- create: `make new user playlist` / `folder playlist` with `at` its parent.
- genre: `track.genre = value`.
Persistent IDs are the same 16-hex-digit values the framework returns, so they are the join key.
- Alternative: the `osakit` crate (in-process OSA). Rejected for now: one more dependency for no behaviour gain, and shelling out makes scripts easy to run by hand while debugging.
- Each write is one `osascript` call; a batch of adds to one playlist is sent as one call to keep it fast.

### D3. Readiness from an Automation probe
`write_readiness` runs a no-op script (`Application("Music").name()`). Error -1743 (not authorised) → `Blocked("Allow Curria to control Music in System Settings")`. Scripting launches Music if it is closed, so "Open Music" is not a state. A smart or built-in playlist target is refused before any script runs, as the shared smart-playlist rule already requires.

### D4. Playlist-membership backup
`back_up` cannot copy `Music Library.musiclibrary` safely. Instead, before the first change to an existing playlist in a batch, it writes `backups/apple-music/<playlist persistent id>-<millis>.json` holding the playlist's name and its track persistent IDs in order, taken from the framework read. Newly created playlists need no backup. Keep the last 10 per playlist. `back_up` returns the backup directory. This needs the trait's `back_up` to know which playlists a batch touches; the adapter records the first-touch per playlist inside `add_to_playlist` instead, so the trait stays unchanged.

### D5. Location and platform
`HomeLocation::AppleMusic { backup_dir }`. The variant exists on every platform so a stored home deserialises anywhere, but `open` returns an error off macOS. The adapter module and the `objc2-*` dependencies are `cfg(target_os = "macos")` (target-specific dependencies in `Cargo.toml`). `LibraryStanding` gains `apple_music_found`, true when the framework loads a library with at least one song.

### D6. Fresh reads after writes
The framework caches a snapshot. Each `read` creates a new `ITLibrary` (or calls `reloadData`) so a sync after writes sees them.

### D7. Spike first
Before building the adapter, a `examples/apple_music_probe.rs` loads the library from an unsigned `cargo run` binary and prints counts, and runs one JXA add to a scratch playlist. It answers: does the framework load without signing or entitlements, and does the Automation prompt appear for a terminal-launched binary. If the framework refuses, D1 falls back to reading through JXA and this design is updated before going on.

**Findings (2026-12-20):** D1 confirmed: the framework loads from an unsigned `cargo run` binary with no entitlements (88 songs, 84 cloud-only, 8 built-in playlists hidden). D2/D3 confirmed: a JXA `duplicate` by persistent ID added a song to a plain playlist, and the framework loaded again in the same process saw the new membership (D6). Automation permission goes to the app that launched the binary, not the binary; the GUI bundle needs its own grant. `isMaster` is deprecated, so built-ins are found by `isPrimary` or a `distinguishedKind`.

## Risks / Trade-offs

- [The framework needs a signed app] → spike first (D7); fallback is JXA reading.
- [Automation permission is granted to the launching app (Terminal, the Curria bundle), not the binary] → the blocked reason tells the user where to grant it; the GUI bundle gets its own `NSAppleEventsUsageDescription`.
- [Persistent IDs change if a user deletes and re-adds a song] → same as Rekordbox content IDs; sync treats it as a removal plus a new track.
- [Writing genre tags into purchased `.m4a` files could disturb the purchase atoms (`apID`, `ownr`)] → a test asserts those atoms survive a genre write.
- [Music edits iCloud Music Library playlists asynchronously] → a write is reported done when Music accepts it; a later sync is the check.
- [Shelling out is slow for big batches] → batch adds per playlist into one script.
