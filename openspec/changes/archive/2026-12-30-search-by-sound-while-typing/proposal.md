# Proposal

## Why

Typing in the search box lists only names, and Return adds the songs that sound like the words. The same words so give different results. The first search by sound also waits for a model to load.

## What Changes

- Sounds are searched after a short pause in typing, so typing and Return give the same results. Return searches at once.
- The model that reads the words is loaded when the app starts, or once it has been downloaded.
- "Press Return to search by sound" shows only while that model is not loaded.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `desktop-app`: a search by sound follows typing, and is ready soon after the app starts.

## Impact

- `curria-gui`: the search box, the search state and the query worker. No change to the library or to stored data.
- Memory: the model, about 900 MB, is held from launch instead of from the first search.
