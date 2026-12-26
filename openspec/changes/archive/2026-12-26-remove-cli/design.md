# Design

## Context

See proposal.md for why. `src/cli` is a client of the library, and `src/main.rs` only calls it. Three things outside it depend on it:

- `examples/feature_integration.rs` uses `cli::presenters::print_eval_report`.
- Errors in `src/modeling/errors.rs` and `src/modeling/suggest_candidates.rs` name `curria` commands. The app can show these.
- Tests check for those command names, and use the duplicate finder.

## Goals / Non-Goals

**Goals:**
- No CLI code, dependency, message or spec wording is left.
- The app behaves as before, apart from the reworded messages.

**Non-Goals:**
- Reorganising the library. Splitting large modules and tests is separate work.
- Removing library options the app does not use yet but tests or the research examples do, such as training as of a date, section matching and the tempo filters.
- Removing `WriteToHome`. The CLI did not call it, so it is not part of this change.

## Decisions

- **Remove the duplicate finder too.** The CLI was its only client, and duplicates are expected in a library rather than cleaned up. Keeping it would leave tested code nobody can reach. `SongKey` and `compute_file_hash` stay in `src/catalog/dedup.rs`, because syncing, training and the app use them.
- **Move `print_eval_report` into `src/lab`.** Only a research example still uses it, and `lab` is the feature for that code. Inlining it in the example was the alternative; `lab` already holds the examples' shared progress printer.
- **Reword errors around the missing step.** They say, for example, that songs have not been listened to yet and that updating the library does it. The library must not name buttons, which belong to the app.
- **Keep `default-members = ["."]`.** Building at the root still skips the GUI toolkit. The app keeps running with `-p curria-gui`.
- **Remove the `deduplication` spec at archive.** All of its requirements go, so an empty spec would be left.

## Risks / Trade-offs

- [No way to train or classify from a terminal] → The app's updates do both, and the examples cover experiments.
- [Deleting code leaves other helpers unused, which the compiler does not report for public items] → Search for callers of each public item the CLI imported.
- [Rewording an error breaks code that matches on its text] → Search the app for matches on message text before rewording.
