## Why

New music arrives untagged, and curria's guesses for it are scattered through the library. The user asked for one queue where they can confirm them. The library has 94 songs with no rating today.

## What Changes

- The [New songs screen](https://claude.ai/artifact/TNMNxmT6w5S1nvmXzY4uoV#artboard-New) plays one unrated song at a time, with curria's suggested tags already filled in.
- Every tag has a button that steps through yes, partly and no. Nothing counts until the user confirms the song.
- Tags have keys on the left hand, five to a row: **Q W E R T, A S D F G, Z X C V B**, for the first 15 tags in the order they were created. The letters shown match the user's keyboard.
- Enter confirms. Skip goes on without rating. Undo takes the last confirmation back.
- The list works like a teaching run: songs keep their places, confirmed ones too, until the app restarts, and the user can go back to any of them.
- Songs further down the queue can be confirmed without opening them.
- The number of songs waiting is shown in the navigation.

## Capabilities

### New Capabilities

- `new-songs-screen`: reviewing songs that have no rating yet.

### Modified Capabilities

None.

## Impact

- **Depends on**: `redesign-library-screen` and `train-as-you-tag`.
- **Code**: `curria-gui/`, plus a query for unrated songs in the library crate and saving several ratings at once.
- **Data**: none.
