# Proposal

## Why

Searching for a tag by its name ranks songs only by how much they sound like the word. Songs the user has given that tag can be far down the list, below songs that are not in it.

## What Changes

- When the wanted words are exactly a personal tag's or saved sound tag's name, the songs with that tag come first in the sound results, then the rest as before.
- Songs partly in a personal tag come after those fully in it.
- Within each group, songs stay ordered by how much they sound like the words.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `semantic-search`: a search for a tag's name puts its songs first.

## Impact

- Library: `src/search/` and `LabelRepository`. No change to the schema or to `curria-gui`.
