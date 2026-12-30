# Tasks

Screenshots use a copy of the library.

## 1. The library

- [x] 1.1 Add `IntensityStep`, from −10 to 10, in `src/sets/`, with its words and whether a song fits it. Verify with unit tests for +5, 0, −5, the edges of the window, both open ends, and a number out of range

## 2. Narrowing the suggestions

- [x] 2.1 Narrow by the chosen step instead of a direction in `next_songs.rs` and `set_panel.rs`, ordering unranked songs by closeness to the step's target. Verify with state tests: with and without a search, ranked and unranked, a song with no intensity, another song selected in the set, and a name match still shown as calmer

## 3. The menu

- [x] 3.1 List Any and the steps in a menu that shows them all in `compare_bar.rs`, with the short form on the button. Verify with window tests that choose +10 and −10 with the keyboard
- [x] 3.2 Replace the screenshot example's `similar`, `more` and `calmer` with `intensity=STEP`, add `intensities`, which opens the menu, and list both in `CLAUDE.md`. Verify with screenshots of the open menu and of +5 chosen, at 960×600 and the default size

## 4. Integration

- [x] 4.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
