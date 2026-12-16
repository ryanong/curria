## Why

Curria can find and tag songs, but the point is an evening of music in the right order. A **journey** is a set the user builds in curria, and building it needs the library beside it.

## What Changes

- A journey panel sits beside the Library. [Small](https://claude.ai/artifact/TNMNxmT6w5S1nvmXzY4uoV#artboard-Library), it is a dense list; [expanded](https://claude.ai/artifact/TNMNxmT6w5S1nvmXzY4uoV#artboard-Set), it takes most of the window and the library becomes a narrow list.
- A journey has named sections, such as Beginning, Middle and End. The user can add, rename, remove and move them.
- The whole journey is drawn as one picture, coloured by intensity, with a line under each song in its tag's colour.
- Songs are dragged from the library into a journey and dragged to reorder. The keyboard can do the same.
- With a song selected in the journey, the library offers **Similar**, **More intense** and **Calmer**, and shows which songs share or blend with its key.
- Songs can be sorted by title, tag, intensity, key or length within each section.
- Journeys are saved as they are edited, and edits can be undone.
- A finished journey can be sent to the DJ's own library as a playlist, through the changes that wait on Sources.

## Capabilities

### New Capabilities

- `journeys`: building, saving and sending an ordered set of songs.

### Modified Capabilities

None.

## Impact

- **Depends on**: `redesign-library-screen` (the screen it extends) and `add-sources-screen` (sending). Everything except sending works without the second.
- **Code**: a journeys module in the library crate, and `curria-gui/`.
- **Data**: new tables for journeys, their sections and their songs.
- **Words**: "journey" is for sets built in curria. "Playlist" stays for those in the DJ app.
