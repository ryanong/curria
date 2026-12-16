## Why

Keeping curria current takes five jobs in the right order (sync, ingest, analyze, train, classify), and changes to the DJ's own library are written the moment they are asked for. The [Sources screen](https://claude.ai/artifact/TNMNxmT6w5S1nvmXzY4uoV#artboard-Sources) replaces the jobs with one update, and holds changes until the user approves them.

## What Changes

- **Update now** runs whatever is needed, in order, and shows each step in plain words. The user can keep working and can stop it.
- Changes to the home library wait in a list. The user approves the ones they want, and only then are they written.
- The list survives closing the app, and waits if the home cannot be written now, for example while Rekordbox is open.
- Playlists that teach a tag are shown and managed here.
- When no home library has been chosen, the screen offers to choose one. The user's library has none today.
- **BREAKING**: the separate job buttons go from the app. The CLI commands stay.

## Capabilities

### New Capabilities

- `sources-screen`: one update, the home library, and playlists that teach.

### Modified Capabilities

- `library-sync`: changes to the home can be queued and approved.
- `desktop-app`: long jobs are run as one update.

## Impact

- **Depends on**: `redesign-library-screen`. With `train-as-you-tag`, the update's learning step is the full check.
- **Code**: `curria-gui/`, and in the library crate an update use case that joins the five existing ones, and the queue.
- **Data**: one new table for waiting changes.
- **Used by**: `add-journeys`, which sends journeys through the queue.
