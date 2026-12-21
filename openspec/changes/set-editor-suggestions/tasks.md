# Tasks

## 1. Ranking

- [x] 1.1 Add an "after this song" ranking use case returning fit 0–100 for songs not in the set, and verify unit tests that a near-duplicate ranks first and set members are excluded
- [x] 1.2 Add a "between" ranking from track-end and track-start windows, and verify a test that a song matching both joins outranks one matching only the first, and that the last song falls back to after
- [x] 1.3 Keep intensity filters, key-blend marks and search narrowing working on the ranked list, and verify the existing next-songs tests updated for ranking

## 2. Set editor

- [x] 2.1 Keep the set beside the suggestions list and remove the small/expanded toggle (the set is always editable), and verify the sets GUI tests for sections, drag and undo still pass
- [ ] 2.2 Turn the list beside the set into ranked suggestions with a fit column, keeping the mode toggle, filters, search and add buttons, and verify a state test that switching mode re-ranks and adding inserts after the selected song
- [ ] 2.3 Show song, artist, time played and time left when pointing at the picture, and verify a unit test of the time at a point and by running the app

## 3. Integration

- [ ] 3.1 Run `cargo test` and `openspec validate set-editor-suggestions --strict`, and verify both pass
