# Proposal

## Why

Many songs a DJ has never reach their DJ app: Bandcamp downloads, promos, rips waiting to be sorted. Curria can only see what the home library holds, so those songs can't be searched, tagged or put in a set until they are imported into the DJ app first. The Sources screen has also drifted from the design: it shows the update steps and a create-playlist form when idle, where the design shows the home library's details, and it has no place for other sources.

## What Changes

- Add **watched folders**: any number of folders whose audio files Curria reads alongside the home library. Each update reads them; files that left a folder are marked absent like home songs.
- Watched-folder songs are tagged, searched, trained on and put in sets like home songs. Their file genre can be written when approved. They are never written to the home: a playlist sent from a set leaves them out and names them, as it does for any song not in the home.
- A file the home already holds is not read again from a folder.
- Rework the Sources screen to match the design:
  - Main column: the home library card (kind, songs, when it was read, new songs waiting), then **Also watching** with each folder's song count and state and **+ Add a source**, then playlists that teach (song count, tag, songs added since the last read, remove), then songs that couldn't be read.
  - Right panel, when idle: the home library's details (location, last read, New songs / Tags changed / Removed, songs waiting to write back, what blocks writing), with **Update now**, **Review the new songs**, **Change home library** and **Import again**.
  - Right panel, while updating or when changes wait for approval: the update steps and the changes waiting, as now.
- Remove the "Name of a new playlist / Create a playlist" form from the Sources screen. Sets already create playlists.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `library-sync`: adds watched folders, read in the same sync as the home; the one-home rule allows them as extra read-only sources.
- `sources-screen`: adds watched folders to the screen; the idle panel shows the home library's details; teaching playlists show their size and recent additions.

## Impact

- New `watched_folders` table (migration) and `src/catalog/watched_folders.rs` (add, remove, list, read).
- `SyncLibrary` reads watched folders after the home and before marking absent tracks.
- New `Library` API calls to add, remove and list watched folders, with song counts.
- `curria-gui/src/ui/sources_screen.rs`, `teaching_playlists.rs`, `waiting_changes.rs` and state in `curria-gui/src/state/sources.rs`.
- Design canvas: the Sources artboards already show watched folders; the Update artboard keeps its layout.
