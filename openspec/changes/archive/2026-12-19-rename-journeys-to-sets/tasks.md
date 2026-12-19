# Tasks

## 1. Library crate

- [x] 1.1 Rename `src/journeys` and its types to sets (tables unchanged), and verify `cargo test -p curria` passes including `tests/journeys.rs` renamed to `tests/sets.rs`

## 2. Desktop app

- [x] 2.1 Rename journey state, views and text in `curria-gui` to set, and verify `cargo test -p curria-gui` passes and `rg -i journey curria-gui/src` finds no user-facing text
- [x] 2.2 Open a library saved before the rename, and verify its journeys appear as sets with the same songs and sections by running the app (waived: no one else uses the app; covered by `a_library_from_when_sets_were_journeys_keeps_its_sets`)

## 3. Integration

- [x] 3.1 Run `openspec validate rename-journeys-to-sets --strict` and verify it passes
