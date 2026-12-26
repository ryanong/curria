# Tasks

## 1. Free what depends on the CLI

- [x] 1.1 Move `print_eval_report` to `src/lab` and use it from there in `examples/feature_integration.rs`; verify with `cargo check --examples --features lab`
- [x] 1.2 Reword the errors in `src/modeling/errors.rs` and `src/modeling/suggest_candidates.rs` that name `curria` commands, after checking that the app does not match on their text; update `tests/classifier_inputs.rs` and verify it passes

## 2. Remove the CLI

- [x] 2.1 Before deleting the CLI's parser tests, make sure a library test covers the default training settings (500 epochs, learning rate 0.01) and one covers a query that starts with an unwanted term; verify both pass
- [x] 2.2 Delete `src/cli/` and `src/main.rs`, and the `cli` module and its mention in `src/lib.rs`; verify `cargo check --workspace` passes and `cargo metadata` lists no binary for `curria`
- [x] 2.3 Remove `clap` and `indicatif` from `Cargo.toml`; verify neither is a direct dependency with `cargo tree -p curria --depth 1`
- [x] 2.4 Update `CLAUDE.md`, `curria-gui/README.md` and the comments in `Cargo.toml`, `src/` and `examples/` that mention the CLI or its commands; verify a search for `CLI` and `curria <command>` finds none

## 3. Remove what only the CLI used

- [x] 3.1 Delete `find_duplicates.rs`, `Library::find_duplicates`, their re-exports and the duplicate-group code in `dedup.rs`, with their tests, keeping `SongKey` and `compute_file_hash`; verify `cargo test -p curria` passes
- [x] 3.2 Delete `format_offset`, `explain_track` and `parse_tempo_range`, then any other public item the CLI imported that has no caller left in the library, app, tests or examples; verify by searching for each name

## 4. Check the whole workspace

- [x] 4.1 Run `cargo test --workspace`, the same with `--features=rekordbox,traktor`, and `cargo check --workspace --all-targets --features lab`; verify all pass without new warnings
- [x] 4.2 Draw the app with the screenshot example on a copy of the library; verify it opens as before

## Workflow follow-up

- When archiving, delete `openspec/specs/deduplication/`, which has no requirements left.
- When archiving, reword the Purpose of `openspec/specs/library-api/spec.md`, which mentions the CLI.
