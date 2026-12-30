# Proposal

## Why

A playing song's intensity shape looks different from place to place. The Library shows a line where the song is, the song details and the player bar also dim what is still to come, and a set shows nothing. Song details also dim the whole shape of a song that is not playing, so it looks faded there and bright in its row.

## What Changes

- Wherever the loaded song's shape shows, it has a line where the song is, and the part still to come is dimmed. This adds the line and the dimming to the set's rows and New songs, and the dimming to the Library's rows, the songs beside a set and the songs of a new tag.
- Every other song shows in full colour. In song details, a song that is not loaded is no longer dimmed.
- The set's picture gets the line alone. Nothing in it is dimmed, so the whole set keeps its colours. Beside the line are the time played and the time left in the set. While the user points at the picture, those times are beside the pointer's line instead.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `sets`: the times beside the line where the set is playing.
- `library-screen`: how a shape shows what has been played, the same on every screen, and the exception this makes to equal intensity having an equal colour.

## Impact

- `curria-gui`: the intensity shape and the eight places that draw it. No change to the library, stored data or playback.
- Not included: clicking a shape in New songs still does nothing.
