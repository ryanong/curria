## Why

Building a set is mostly answering "what goes next?". Today the library narrows by intensity relative to the selected song, but it does not rank by how well a song follows, nor help fill the gap between two songs already placed. The small/expanded journey views also no longer fit the unified frame.

## What Changes

- Opening a set fills the main area with the set: its picture split into sections, then its songs grouped by section. It is always editable; there is no edit or done mode.
- The right panel suggests what comes next for the selected song, in two modes:
  - **After this song**: ranked by how alike songs are to it (sound, intensity, key, tempo).
  - **Between this and next**: ranked by how well a song's start meets the selected song's end and its end meets the next song's start.
- Each suggestion shows a fit percentage; blending keys are marked; Similar / More intense / Calmer still narrow the list; a search narrows it too.
- Hovering the set picture names the song under the pointer, and shows time played and time left in the set at that point.
- **BREAKING** (UI only): the small and expanded journey views are removed.

## Capabilities

### New Capabilities

### Modified Capabilities
- `journeys`: "Find the next song" gains the two ranking modes and fit; "Small and expanded" is replaced by one set editor; the picture gains hover details.

## Impact

- `curria-gui`: `journey_panel`, `journey_size`, `journey_view`, `next_songs`, `journey_picture`; library crate: a next-song ranking use case in `src/journeys` (or `src/sets` after the rename).
- Depends on `rename-journeys-to-sets` (wording) and `unified-app-shell` (frame, sidebar set list).

## Design reference

"Curria unified" canvas: https://claude.ai/artifact/4gJNrJaLb1HVufBiUSB1vE, boards: Set (`Set`).
