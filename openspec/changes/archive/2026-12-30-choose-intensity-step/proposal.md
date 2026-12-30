# Proposal

## Why

Beside a set, suggestions can only be narrowed to Similar, More intense or Calmer. More intense covers everything from a slight lift to a leap, so the user cannot ask for the size of change the set needs.

## What Changes

- The intensity menu offers Any and steps from +10 to −10 in place of Similar, More intense and Calmer. +10 is much more intense, +5 more intense, 0 similar, −5 calmer and −10 much calmer.
- A step lists songs about that much more or less intense than the selected song, not everything on that side of it. +10 and −10 also take in everything beyond them.
- Name matches still say "similar", "more intense" or "calmer".

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `sets`: suggestions are narrowed by a chosen step of intensity instead of three directions.

## Impact

- Library: a new intensity step in `src/sets/`, beside `Direction`, which stays for describing name matches.
- `curria-gui`: `ui/compare_bar.rs`, `state/next_songs.rs`, `state/set_panel.rs`, their tests, and the screenshot example's words.
- No change to the schema, the fit or stored data.
