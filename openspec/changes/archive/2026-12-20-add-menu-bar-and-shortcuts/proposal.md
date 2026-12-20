# Proposal

## Why

The desktop app has no menu bar and no app-wide keys: ⌘Q does not quit, and space only plays or pauses on New songs and Teach. A Mac app is expected to answer the standard keys, and a music app to play and pause from anywhere.

## What Changes

- A macOS menu bar: Curria, File, Edit, View, Playback and Window menus, each listing its shortcut.
- Standard macOS keys: ⌘Q quit, ⌘W close window, ⌘M minimise, ⌘H hide, ⌥⌘H hide others, ⌃⌘F full screen, and ⌘X/⌘C/⌘V/⌘A/⌘Z/⇧⌘Z in text fields.
- App-wide playback keys: space plays or pauses, ← and → jump 10 seconds, ⌘← and ⌘→ go to the previous and next song.
- Navigation keys: ⌘1–⌘5 open Library, New songs, Personal tags, Sound tags and Sources; ⌘F focuses search.
- File keys: ⌘N new set, ⇧⌘N new tag, ⌘R update the library.
- Song lists: ↑/↓ move the selection, Return plays it, Esc cancels the current screen's pending action or clears the selection.
- The per-screen space handlers on New songs and Teach give way to the app-wide one; their behaviour is unchanged.
- Not included: ⌘, (no settings screen yet) and ⌘[ / ⌘] (screens keep no history).

## Capabilities

### New Capabilities
- `app-shortcuts`: the menu bar and the keyboard shortcuts that work across the app, and how they coexist with screen-specific keys and typing.

### Modified Capabilities

## Impact

- `curria-gui`: app startup (menus, key bindings, actions), `MainWindow` (action handlers, focus), song lists, the New songs and Teach screens (remove their own space handling).
- No library or data changes. No new dependencies: GPUI provides actions, key bindings and menus.
