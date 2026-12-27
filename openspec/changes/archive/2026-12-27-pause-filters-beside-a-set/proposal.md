# Proposal

## Why

The Filters button is only in the Library, but its filters also hide songs beside a set, where nothing shows that they are on or lets the user turn them off.

## What Changes

- Beside a set, the Library's filters hide nothing. They apply again back in the Library.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `library-screen`: the filters apply only in the Library.

## Impact

- `curria-gui`: `state/track_list.rs`, `state/shown_songs.rs`.
- `search-beside-a-set` rules out filters beside a set, which this agrees with.
