## Why

The library already parses unwanted terms and can explain matches, but the app shows neither, so a search like "warm tribal drums -vocal" gives a list with no hint of what curria understood or why a song is there.

## What Changes

- Under the search box, the app shows what it looked for and what it left out, and whether each left-out term lowered a sound or excluded a tag.
- Each result shows a short reason it matched, from its grounded explanation and sound likeness.

## Capabilities

### New Capabilities

### Modified Capabilities
- `desktop-app`: "Search the library" shows the query's interpretation and a reason per result.

## Impact

- `curria-gui`: `state/search.rs`, `library_screen.rs`, `song_list.rs`; uses existing `semantic-search` reports.

## Design reference

"Curria unified" canvas: https://claude.ai/artifact/4gJNrJaLb1HVufBiUSB1vE, boards: Search (`Search`).
