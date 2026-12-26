# Proposal

## Why

The command-line client was only there for development. The desktop app is now the product, and the CLI costs about 1,900 lines, two dependencies and specs written in terms of commands nobody runs.

## What Changes

- **BREAKING**: the `curria` command-line program is removed, with every command and flag. The root package becomes a library only.
- **BREAKING**: finding and resolving duplicate songs is removed. Only the CLI offered it. Copies of a song are still recognised wherever the app accounts for them.
- Search results as a printed table, per-result explanations and the homogeneity display are removed. Only the CLI showed them.
- Messages that told the user to run a `curria` command say what is missing in plain words instead.
- Ingest, analysis, training, classification, readiness and search stay in the library, and behave as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `deduplication`: every requirement is removed.
- `library-api`: use cases are described without a CLI beside them.
- `desktop-app`: building the library, not the CLI, must not compile the GUI toolkit.
- `audio-ingestion`: ingest is described as a library operation, and progress as reported rather than drawn.
- `track-classification`: classification is described as a library operation that returns its report.
- `taxonomy-training`: training settings are options rather than flags.
- `semantic-search`: search options are described without flags; the display-only requirements are removed.
- `label-readiness`: the readiness report is an operation rather than a command.
- `label-history`: a user-started training is described without its command.

## Impact

- Removed: `src/cli/`, `src/main.rs`, `src/catalog/find_duplicates.rs`, the duplicate-group code in `src/catalog/dedup.rs`, and helpers only the CLI called.
- Dependencies removed: `clap`, `indicatif`.
- Changed: `src/modeling/errors.rs`, `src/modeling/suggest_candidates.rs`, `examples/feature_integration.rs`, tests, `CLAUDE.md` and `curria-gui/README.md`.
- Libraries on disk and the schema are unaffected.
