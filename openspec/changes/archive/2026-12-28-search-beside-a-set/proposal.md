# Proposal

## Why

Beside a set, the selected song always affects the list: it orders the library by fit, and drops songs from a search by feel. There is no way to look through the library, or search it, without that.

## What Changes

- What is listed beside a set gains a third choice, Whole library, beside After this song and Between this and next.
- With it, the list and the search ignore the selected song: no fit, key marks, Similar, More intense or Calmer, and no song left out.
- The song stays selected, so an added song still goes after it.
- It stays on for every song and set, and when the app is reopened, until the user chooses another.
- The choices also show when no song is selected.
- It also gains Before this song: songs that lead into the selected one, added in front of it.
- The search moves to the top of the panel. Under it, one line with two menus replaces the "What comes next?" heading and its rows of buttons, and All, Name and Feel show only while searching, to leave the height to the songs.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `sets`: the suggestions beside a set can be turned off, leaving the whole library and its search; songs can be found to go before one; the choices fit on one line.
- `library-screen`: beside a set, All, Name and Feel show only while searching.

## Impact

- `curria-gui`: `state/set_panel.rs`, `state/settings.rs`, `ui/compare_bar.rs`, the rows beside a set, and `examples/screenshot.rs`.
- Library: one new value in the config file (`src/infra/config.rs`), and a ranking for Before (`src/sets/`). No change to the schema.
- Does not depend on `add-songs-anywhere` or `browse-by-artist`.
