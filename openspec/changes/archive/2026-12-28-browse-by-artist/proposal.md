# Proposal

## Why

From a song there is no way to see what else the library has by its artist or from its album, or whether the user tends to put that artist in sets.

## What Changes

- A song's menu gains Go to artist and Go to album.
- They open the Library narrowed to that artist or album, with a chip that clears it.
- A line above the list says how many of those songs there are, how many are used in sets and in which, and the tags they mostly have.

## Capabilities

### New Capabilities
- `artist-and-album-views`: the Library narrowed to one artist or album, and what it says about them.

### Modified Capabilities

None. The Library's rows, sorting, search and playback work as they do now, on fewer songs.

## Impact

- `curria-gui`: `state/track_list.rs`, `state/selection.rs`, `state/search.rs`, `state/names.rs`, `ui/library_screen.rs`, and the song menu.
- No change to the library or its schema: artists, albums, tags and each set's songs are already loaded.
- Build after `add-songs-anywhere`, which adds the menu.
