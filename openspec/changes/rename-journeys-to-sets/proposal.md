## Why

DJs call an ordered playlist for a gig a set. "Journey" is curria's own word and has to be explained; "set" does not.

## What Changes

- Everywhere the user sees it, a journey is called a set: sidebar, headings, buttons, import review and messages.
- Code names follow: `journeys` modules, types and tests become `sets`.
- Stored data keeps working: existing journeys open as sets with nothing lost.

## Capabilities

### New Capabilities

### Modified Capabilities
- `journeys`: the user-facing name becomes "set".

## Impact

- `src/journeys/*`, `src/library.rs`, `curria-gui` journey views and state, `tests/journeys.rs`, `curria-gui/tests/journeys.rs`.
- `review-import-tags` wording ("tag, journey or ignore") becomes "tag, set or ignore" when both land.

## Design reference

"Curria unified" canvas: https://claude.ai/artifact/4gJNrJaLb1HVufBiUSB1vE, boards: every board (sidebar Sets list) and Set (`Set`).
