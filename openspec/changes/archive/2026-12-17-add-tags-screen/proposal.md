## Why

Tags are the user's own words, so the app needs a place to create one, teach it, and see whether curria has understood it. Today a tag appears only as a side effect of labelling a song, and how well it works is a table in the terminal.

## What Changes

- The [Tags screen](https://claude.ai/artifact/TNMNxmT6w5S1nvmXzY4uoV#artboard-Tags) lists every tag with its number of songs, how well curria knows it in plain words, and the next useful thing to do.
- **Create a tag** takes [a name](https://claude.ai/artifact/TNMNxmT6w5S1nvmXzY4uoV#artboard-NewTag), then [teaches it](https://claude.ai/artifact/TNMNxmT6w5S1nvmXzY4uoV#artboard-NewTagTeach) in one of two ways:
  - describe it, hear the closest songs, and answer Yes, Partly or No for each, or
  - use a playlist from the home library.
- A progress bar counts songs answered Yes towards the 50 curria needs before it can check itself.
- The user can create the tag early or finish later, and keeps their answers either way.

## Capabilities

### New Capabilities

- `tags-screen`: seeing how well each tag is known, and creating and teaching a new one.

### Modified Capabilities

None.

## Impact

- **Depends on**: `redesign-library-screen` (navigation, shapes, playback) and `train-as-you-tag` (Partly, and learning as the user answers).
- **Code**: `curria-gui/`, using existing use cases for search, rating, training playlists and readiness.
- **Data**: none.
