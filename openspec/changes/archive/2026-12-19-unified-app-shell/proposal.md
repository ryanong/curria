## Why

Each area of the app grew its own layout, so moving between Library, tags, sets and Sources feels like moving between different apps. One frame, the same song details everywhere, and the same table columns make the app feel like a single library, the way music players do.

## What Changes

- A sidebar replaces the top navigation bar. It holds Library and New songs (with a count), then lists the user's sets, personal tags and sound tags, then Sources at the bottom. It can be collapsed to icons.
- Every area uses the same frame: sidebar, a main list, a right panel for the selected item, and the player along the bottom.
- One song details panel is used for the selected song in Library, a personal tag, a sound tag and New songs. Its top half is always the same; its bottom half depends on the area.
- Song tables show BPM, key, length and up to two tags as small pills.
- The player shows key and BPM, and asks about the playing song's unrated suggestion with Yes, Partly and No.
- **BREAKING** (UI only): the top navigation bar proposed in `add-sound-tags` is replaced by the sidebar.

## Capabilities

### New Capabilities
- `song-details`: the panel that shows one song's facts, tags, sound tags and sets, shared by every song list.

### Modified Capabilities
- `desktop-app`: navigation moves to a collapsible sidebar that lists sets and tags; song tables gain BPM and show the top two tags.

## Impact

- `curria-gui/src/ui`: `main_window.rs`, `nav_bar.rs` (becomes the sidebar), `library_screen.rs`, `song_list.rs`, `player_bar.rs`, `teach_aside.rs`; a new song details view.
- `curria-gui/src/state/navigation.rs` gains set and tag destinations and the collapsed flag.
- `add-sound-tags` task 5.2 and its `desktop-app` delta are superseded by this change.

## Design reference

"Curria unified" canvas: https://claude.ai/artifact/4gJNrJaLb1HVufBiUSB1vE, boards: every board for the frame; Library (`Main`), New songs (`New`), Personal tag (`Tag`) and Sound tag (`Sounds`) for song details.
