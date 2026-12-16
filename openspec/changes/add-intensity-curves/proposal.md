## Why

A DJ picks the next song by how it builds and falls, and curria can only show one number per song. A shape of each song's intensity from start to end makes that visible at a glance, and the Library, Teach, New songs, Tags and Journey screens are all designed around it.

## What Changes

- Analysis measures how intense a song is in 60 equal parts of its length, each from 0 to 100: half how loud it is, half how many notes and hits start per second.
- The scale is the same for every song, so two songs can be compared.
- Each song also gets an overall intensity, the average of its parts.
- A library analyzed before this change gets its shapes the next time analysis runs. Training and classification keep working until then.
- `curria analyze` reports how many songs still need a shape.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `audio-analysis`: the analysis pass also measures intensity over the length of a track.

## Impact

- **Code**: `src/features/` (a new estimator, its storage, and what counts as needing analysis) and a migration.
- **Data**: one new table. Existing feature rows are not recomputed or invalidated.
- **Time**: one analysis pass over the existing library, which decodes every file once.
- **Used by**: `redesign-library-screen`, `add-tags-screen`, `add-teach-screen`, `add-new-songs-screen` and `add-journeys`.
