# Tasks

## 1. The keys after a click

- [x] 1.1 Reproduce with window tests that click a row and then press ←, →, ↑ and ↓, and that click a play button, select another song and press Return and Space. Verify that the arrow tests fail for the reasons in the design; the Return and Space tests pass already and are kept
- [x] 1.2 Make the arrow keys reach the app's actions from a focused table, and leave the selected row to the app. Verify with the arrow tests of 1.1, and that a song's menu still opens its submenu with →

## 2. Integration

- [x] 2.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
