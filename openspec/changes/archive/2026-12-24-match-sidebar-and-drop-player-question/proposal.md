# Proposal

## Why

The app had drifted from the design canvas. The sidebar gave no sense of size and had no quick way to make a set or a tag, and its letter badges read as placeholders. The player bar's "Feels X?" question repeated what the song details panel and Teach mode already ask, and crowded the bar.

## What Changes

- The sidebar shows how many songs are in the library, in each personal tag and in each saved sound tag. Songs waiting in New songs still stand out.
- The Sets, Personal tags and Sound tags headings each have a `+` that makes a new set, starts a new tag, or opens the sound finder.
- Sidebar entries use line icons in place of letter badges; the collapse control is a panel icon.
- **BREAKING** (behaviour): the player bar no longer asks whether the playing song feels like a suggested tag. Undoing the last rating and adding a tag stay.

## Capabilities

### New Capabilities
None.

### Modified Capabilities
- `desktop-app`: the navigation requirement adds counts and `+` on headings.
- `library-screen`: the player no longer asks about the playing song.

## Impact

- `curria-gui/src/ui/sidebar.rs`, `curria-gui/src/ui/player_bar.rs`, `curria-gui/src/ui/assets.rs`, new icons in `curria-gui/assets/icons/`.
- `TrackList::count_carrying`, `Sounds::saved_counts` and `LibraryState::saved_sound_tag_counts` in `curria-gui/src/state/`.
- The design canvas drops the Feels group from every artboard's player bar.
