# Tasks

## 1. Starting another tag

- [x] 1.1 Reproduce with a state test in `tests/new_tag.rs` that answers songs, starts another tag and looks for the answers in the library. Verify that it fails because the answers are gone
- [x] 1.2 Save unsaved answers before the empty draft starts. Verify with the test of 1.1, and state tests for no answers, a name taken since, a failed save, a tag the library already has, and a draft already being saved
- [x] 1.3 Verify with a window test that + while teaching a tag with answers ends on an empty name field

## 2. Integration

- [x] 2.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
