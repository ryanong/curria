# Proposal

## Why

When an update matches a returning song with its new copy, the copy is dropped from the library. An open set that held the copy still lists it, so every edit to the set fails to save until it is opened again.

## What Changes

- The open set is read again as an update goes on and when it finishes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `sets`: the open set follows what an update changed.

## Impact

- `curria-gui`: `state/set_panel.rs`, `state/apply_event.rs`, `state/sources.rs`.
