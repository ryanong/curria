## Why

The desktop app lists songs, but the user cannot hear one, see how it moves, or tell it what a song feels like without leaving the list. This change builds the Library screen from the [agreed design](https://claude.ai/artifact/TNMNxmT6w5S1nvmXzY4uoV#artboard-Library), along with the navigation, look and player that every other screen uses.

## What Changes

- The window gets a navigation bar (Library, New songs, Tags, Sources) and the new look. The app opens on Library. The other three open the app's present panels until their own changes replace them.
- The song list shows tags, the intensity shape, key and length, with a play button on each row.
- The shape's colour runs from blue (calm) to red (intense). The same intensity always has the same colour.
- Songs can be played. Clicking a point on a shape plays from that point.
- A player at the bottom shows the song, its tags and, when curria has a suggestion, asks "Does it also feel STILL?" with No, Partly and Yes. The user can add another tag there, including a new one.
- Search stays in the user's own words.
- **BREAKING**: the detail panel and its confidence figures go. Suggestions appear in the list and the player instead.

## Capabilities

### New Capabilities

- `playback`: playing songs from the library inside the app.
- `library-screen`: the Library screen's song list, intensity shapes and player.

### Modified Capabilities

- `label-fit`: a rating can be undone.
- `desktop-app`: navigation, the columns of the track table, and where predictions are shown.

## Impact

- **Depends on**: `add-gpui-desktop-app` (complete, and must be archived first so its spec exists) and `add-intensity-curves`. `add-negative-search` makes `-vocals` work in the search box, and `train-as-you-tag` makes answers count straight away. Neither blocks this change.
- **Code**: `curria-gui/`, where most of `src/ui/` is rewritten and the state and workers stay. The library crate gains undoing a rating.
- **Dependencies**: an audio output library in `curria-gui` only. The CLI build is unaffected.
- **Screens built on it**: `add-tags-screen`, `add-teach-screen`, `add-new-songs-screen`, `add-sources-screen` and `add-journeys`.
