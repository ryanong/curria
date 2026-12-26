# Proposal

## Why

Many songs a DJ owns were bought from the iTunes Store and live in Apple Music on their Mac. Today Curria can use only Rekordbox, Traktor or a folder of playlist files as a home, so those songs and the playlists curated in Apple Music cannot be synced, trained on or written back to.

## What Changes

- Add Apple Music as a fourth home kind (macOS only), read from the live Music library: no XML export, no path to choose.
- Read tracks with their persistent IDs and the playlist tree (folders, playlists, smart playlists), hiding Music's built-in playlists (Library, Music, Purchased and the like).
- Skip purchases that are in iCloud but not downloaded as cloud-only, telling the user to download them in Music. Skip DRM-protected `.m4p` files with a new "protected" reason instead of calling them damaged.
- Write only playlist membership and approved genres: add tracks to existing playlists, create playlists and folders, and set a track's genre. Never touch any other Music data.
- Before editing an existing playlist, keep a timestamped copy of its membership, since Music's library database cannot be copied safely.
- Report write readiness as blocked until macOS lets Curria control Music.
- Let the user choose Apple Music from the choose-home panel on the Sources screen, offered only on a Mac where a Music library is found.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `library-sync`: adds Apple Music home requirements (reading, writes, readiness, built-in playlists hidden, protected files skipped); the backup requirement allows a playlist-membership backup for homes whose library cannot be copied; approved genre writes cover Apple Music.
- `sources-screen`: the choose-home panel offers Apple Music on a Mac.

## Impact

- New `src/catalog/home/apple_music/` adapter and a `HomeLocation::AppleMusic` variant in `src/catalog/home/location.rs`, all behind `cfg(target_os = "macos")`.
- New dependency `objc2-itunes-library` (plus `objc2` / `objc2-foundation`), macOS only. Writes shell out to `osascript`; no crate.
- New `SkipReason::Protected` and matching `UnreadableReason`, shown in the sync report and on the Sources screen.
- `LibraryStanding` gains an `apple_music_found` flag; the GUI choose-home panel gains an Apple Music option.
- Curria needs macOS Automation permission for Music; the first write triggers the system prompt.
