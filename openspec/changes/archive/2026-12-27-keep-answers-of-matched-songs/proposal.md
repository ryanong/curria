# Proposal

## Why

When a hidden song returns as a new track, the new track is dropped once the two are matched, along with any tags, set places and sound tags the user gave it in between. And after a listening version goes up, hidden songs lose the embedding they are matched by, so they are never recognised again.

## What Changes

- The hidden song takes over what the user gave the new track, where it has no answer of its own.
- Hidden songs keep their mean listening embedding at any version, and are matched by it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `library-sync`: what a matched song takes from the new track, and what the cleanup of hidden songs keeps.

## Impact

- Library: `src/song_identity/`, and `places_of` in `src/sets/repository.rs`. No change to the schema.
