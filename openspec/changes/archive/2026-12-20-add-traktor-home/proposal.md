# Proposal

## Why

Curria can only use Rekordbox or a folder of playlist files as its home library. DJs who play on Traktor cannot sync their collection or get journeys and teaching playlists written back to where they play.

## What Changes

- Add Traktor as a third home kind, read from and written to Traktor's `collection.nml`.
- Read tracks and the playlist tree (folders, playlists, smart playlists), skipping streaming-only entries as cloud-only.
- Write only playlist membership: add tracks to a playlist, create playlists and folders. Never touch the collection's track entries, cues, grids or any other Traktor data.
- Refuse writes while Traktor is running ("Close Traktor") and back up `collection.nml` before each write batch.
- Find the installed collection in the newest `Traktor X.Y.Z` folder, or accept a path the user gives.
- Let the user choose Traktor from the CLI (`home --traktor [COLLECTION_NML]`) and from the choose-home panel on the Sources screen.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `library-sync`: adds a Traktor home requirement alongside the Rekordbox one, with its write-readiness and backup scenarios.

## Impact

- New `src/catalog/home/traktor.rs` adapter and `HomeLocation::Traktor` variant in `src/catalog/home/location.rs`.
- New dependency `quick-xml` (MIT); no feature flag needed.
- A way to detect a running Traktor process (see design).
- CLI `home` command and the GUI choose-home panel gain a Traktor option.
- The `add-sources-screen` choose-home requirement currently names only Rekordbox and playlist folders; once that change is archived, its scenario should also list Traktor.
