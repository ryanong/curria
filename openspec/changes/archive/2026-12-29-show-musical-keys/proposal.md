# Proposal

## Why

Songs show their key only as a Camelot code, such as 8A. A user who also thinks in musical keys has to translate each one while building a set, where the key matters most.

## What Changes

- Settings gains Song keys, a choice of Camelot, Musical or Both. Camelot stays the default.
- The choice applies wherever a song's key is shown. With Both, every song list shows the two keys, including the open set and the songs beside it.
- A key that comes from a song's file follows the choice too. Today "Cm" appears among Camelot codes.
- Sorting by key follows the Camelot wheel. Today it is alphabetical, so 10A comes before 1A.

Not included: searching by musical key, and any change to which keys blend or how fit is worked out.

## Capabilities

### New Capabilities
- `song-keys`: how a song's key is written, shown and sorted, wherever it appears.

### Modified Capabilities
- `preferences`: the choice of song keys is kept.
- `settings-screen`: Settings has a Song keys section.

## Impact

- Library: reading and writing keys (`src/features/`), and a new section in the config file (`src/infra/config.rs`). No change to the schema, and no song is analyzed again.
- `curria-gui`: `state/track_row.rs`, `track_column.rs`, `state/settings.rs`, `state/search_reasons.rs`, Settings, song details, the player bar and every song list.
