## Why

The update already runs read, listen, learn and suggest, and home changes already wait for approval, but in the unified frame Sources needs to show both clearly: what the update is doing, what is waiting to be written to the DJ app, what went wrong, and how a first-time user gets started.

## What Changes

- Sources shows the home library with counts of new, changed and removed songs, the playlists that teach a tag (flagged when changed), and watched problems.
- Sync now shows the update's steps with progress and Cancel in the right panel.
- The update never writes to the DJ app. Everything for the home (new playlists from sets, genre changes) waits in "Waiting for your OK", each skippable, written together with one action after a backup.
- Songs the update could not read are listed with the reason.
- First launch: an empty Library offers to bring in music from Rekordbox, Traktor or a folder, and starts the import review.

## Capabilities

### New Capabilities

### Modified Capabilities
- `sources-screen`: the update stops before writing; waiting changes and unreadable songs are listed; first launch offers a home.

## Impact

- `curria-gui`: `sources_screen.rs`, `waiting_changes.rs`, `teaching_playlists.rs`, `job_bar.rs`, `choose_home.rs`, `library_screen.rs` (empty state); `state/update_steps.rs`, `state/approvals.rs`.
- `review-import-tags` genre writes to the home join the waiting list instead of being written during sync.
- Non-goal: extra watched folders beside the home ("Also watching" in the design) — a later change.

## Design reference

"Curria unified" canvas: https://claude.ai/artifact/4gJNrJaLb1HVufBiUSB1vE, boards: Sources (`Sources`), Updating (`Update`), First launch (`Welcome`).
