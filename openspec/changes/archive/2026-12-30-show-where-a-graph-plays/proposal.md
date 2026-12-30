# Proposal

## Why

Clicking an intensity graph plays from that point, but nothing shows the point before the click. On a set, how much has played and how much is left is written below the graph, away from the pointer. Add tag takes room in the player bar, and songs can be tagged from song details and their menu.

## What Changes

- Pointing at an intensity graph shows a thin white line where a click would play from.
- On the set's graph, the time played is on the left of the line and the time left on its right. The line below the graph keeps the song and its artist.
- The player bar no longer offers Add tag, nor the Undo for a tag added there. It still shows the song's tags.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `playback`: a graph shows where a click would play from.
- `sets`: the times are beside the line on the set's graph.
- `library-screen`: the player bar shows tags without changing them.

## Impact

- `curria-gui`: the intensity graph, the set's picture, the player bar and the state behind its Add tag and Undo. No change to the library.
