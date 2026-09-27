## Why

The code is organised by technique (`audio`, `mel`, `store`, `eval`) rather than by domain, and the boundaries between concerns are held up by comments rather than by the compiler. `store.rs` is a 1,400-line repository for every table that imports domain types from four other modules; `commands/train.rs` and `commands/classify.rs` hold the business logic of training and gating inline with their output; and the rule that tag-derived metadata "must never reach the classifier" exists only as a doc comment on a 19-field `TrackRecord` that every module passes around.

A GUI is planned. It will link the library crate directly, stay resident, and need progress, cancellation and typed errors — none of which the current command-shaped code can give it. Restructuring now, before a second client exists, is the cheapest point to do it.

The same review found a bug in candidate selection: `curria readiness --label X` offers tracks the user has already labeled by hand, and hides every track the model has made any prediction for.

## What Changes

- **Reorganise the crate into domain contexts**: `catalog` (tracks, tags, labels, import, dedup — what the user asserts), `signal` (decode, resample, STFT), `embedding` and `features` (versioned machine-derived facts), `modeling` (featurization, classifier, evaluation, readiness), `search`, plus `infra` (database, migrations, paths, config) and `cli`.
- **Split `store.rs` into per-context repositories** over a shared connection, with a unit of work for writes that span contexts. Migrations stay central.
- **Split `TrackRecord`** into `AudioSource` (id, path, duration) and `TrackTags`; the derived contexts and modeling only ever see `AudioSource`, making the no-tags-in-the-classifier rule a type error rather than a convention.
- **Catalog owns the labels table and every label write.** `source` becomes an enum; modeling proposes predictions through catalog rather than writing rows. This is the seam a follow-up change will use to add an approve/reject lifecycle.
- **Extract a `TrainedModel` aggregate** and move training and classification into use-case services that return reports instead of printing.
- **A GUI-ready library API**: use cases callable without the CLI, no terminal output from the library, progress reporting and cancellation for long-running work, and typed errors.
- **Cleanup**: `main.rs` stops recompiling every module and uses the library crate; duplicated constants and helpers are merged; code unreachable from both the binary and `examples/` is removed; research-only code used by `examples/` moves behind a `lab` feature.
- **Fix candidate selection**: suggestions for a label target tracks that do not manually carry that label, regardless of their other labels or predictions; classification runs over every track but never predicts a label the track already carries.

No schema changes. CLI flags and output are unchanged apart from the candidate-selection fix.

## Capabilities

### New Capabilities

- `library-api`: the library crate as a client-independent API — use cases invocable without the CLI, no terminal output, progress and cancellation for long-running operations, typed errors a client can match on

### Modified Capabilities

- `label-readiness`: candidate suggestion for a label MUST exclude tracks already manually carrying that label, and MUST NOT exclude tracks for carrying other labels or predictions
- `track-classification`: classification runs over every track and stores predictions only for labels the track does not already carry (manually or as a prediction); `--all` clears predictions first but never overrides a manual label

## Impact

- Every file under `src/` moves or changes; `store.rs`, `commands/train.rs`, `commands/classify.rs`, `analyzer.rs` are dissolved into their contexts.
- `tests/integration_tests.rs` and `examples/` update their imports; `examples/` gain `required-features = ["lab"]`.
- `indicatif` becomes a CLI-only concern; `thiserror` (already a dependency) is used for library errors, `anyhow` stays in the CLI.
- Existing databases open unchanged.
