# Design

## Context

Reproduced with window tests:

- The toolkit's table binds ↑, ↓, ← and → for itself. A click on a row gives the table focus, and its bindings are closer to the focus than the app's. Columns cannot be selected, so ← and → then do nothing.
- The table also keeps a selected row of its own. After a click, ↑ and ↓ move that row and its highlight, while the app's selected song stays the one clicked.
- A click on a button does not move the focus to it, and the app's Return comes before a focused button's. Return and Space therefore already do the same after a click on a button.

The shortcut tests set up playback and selection without clicking in the list first, so they missed the first two.

## Goals / Non-Goals

**Goals:**
- One meaning for each key in every song list.

**Non-Goals:**
- Changing what the keys do on a button reached with Tab. Return plays the selected song there, rather than pressing the button.
- Changing the keys of the set panel or New songs.

## Decisions

### Bind the app's keys for the table too
The app binds ↑, ↓, ← and → again for a focused table in the main window, so they reach the app's actions.

- Alternative: keep the table from taking focus. Tab could still reach it, and the keys would fail again.

### The app alone keeps the selected song
The song tables no longer select rows themselves. Otherwise the table's highlight would stay on the row clicked while the app's selection moves on.

## Risks / Trade-offs

- [The app's bindings lose to the table's when bound earlier] → the window tests press the real keys in the real window.
- [A later toolkit focuses a clicked button, or lets it see Return first] → the window tests click a button and then press Return and Space.
