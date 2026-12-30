# Proposal

## Why

Steps from +10 to −10 are many to choose between and say nothing of how intense the songs themselves are. A level from 1 to 10 does, and marking the selected song's level still shows which way is up from it.

## What Changes

- The intensity menu filters by a level from 1, calmest, to 10, most intense, or Any. It replaces the steps from +10 to −10.
- The menu marks the level the selected song is at.
- The level stays as chosen when another song in the set is selected.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `sets`: suggestions are narrowed to an intensity level instead of a step from the selected song.

## Impact

- Library: `IntensityLevel` replaces `IntensityStep` in `src/sets/`, and holds the ends of the intensity scale that the colours use.
- `curria-gui`: the compare bar, the set panel's state, their tests and the screenshot example. No change to stored data.
