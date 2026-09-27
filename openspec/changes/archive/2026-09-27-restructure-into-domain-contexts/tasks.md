## 1. Baseline

- [x] 1.1 Capture CLI output of `list`, `train`, `classify --all`, `readiness`, `readiness --label LYRICAL`, `search "<query>"` and `dedup` on the real library, for diffing before archive
- [x] 1.2 Record the current warning list from `cargo check --bin curria` and confirm the full test suite passes

## 2. Fix Candidate Selection (behaviour change, isolated)

- [x] 2.1 Add failing tests: suggestions for L exclude tracks with a manual L; include tracks manually labeled only with other labels; include tracks with a predicted L
- [x] 2.2 Add failing tests: default classify stores predictions only for labels a track carries neither manually nor as a prediction, including extra labels on manually labeled tracks; a second run leaves existing predictions unchanged
- [x] 2.3 Add failing test: `classify --all` replaces predictions on every track and never stores a prediction for a label the track carries manually
- [x] 2.4 Add `tracks_without_manual_label(label)` for `readiness --label`; make classify iterate every track with an embedding and skip labels the track already carries; remove `get_unlabeled_tracks`

## 3. Cleanup

- [x] 3.1 Make `main.rs` depend on the library crate (`use curria::…`) and declare no modules
- [x] 3.2 Merge the duplicate `CHUNK_SAMPLES` (audio/embeddings) and `mean_embedding` (readiness/embeddings)
- [x] 3.3 Merge the two `median` helpers (tempo/articulation) and reconcile `percentile` (dynamics) with `quantile` (featurization)
- [x] 3.4 Add the `lab` cargo feature; mark every example `required-features = ["lab"]`; move code used only by examples behind it
- [x] 3.5 Delete code reachable from neither the binary nor any example (verify each item with `cargo check --examples --features lab`)
- [x] 3.6 Verify: no dead-code warnings in `cargo check --bin curria`; tests pass; examples compile

## 4. Infrastructure

- [x] 4.1 Create `infra/paths.rs` (db path, config path, CoreML cache dir); remove `embeddings` and `config` dependence on `store::default_db_path`
- [x] 4.2 Create `infra/db.rs` owning connection opening and transactions
- [x] 4.3 Move migrations verbatim into `infra/migrations.rs` as one ordered list, each step tagged with its owning context
- [x] 4.4 Verify the schema-migration integration test and an existing real database open unchanged

## 5. Track Types

- [x] 5.1 Introduce `TrackId`, `AudioSource`, `TrackTags` and `Track` alongside `TrackRecord`
- [x] 5.2 Switch ingest, analyze and training-set assembly to `AudioSource`
- [x] 5.3 Switch search, list and dedup to `Track`/`TrackTags`
- [x] 5.4 Delete `TrackRecord`

## 6. Per-Context Repositories

- [x] 6.1 Catalog repository: `tracks` and `labels`, with `LabelSource` enum replacing string sources
- [x] 6.2 Catalog label writes named for the domain act: `assign_manual`, `propose_prediction`, `clear_predictions`; manual training set and classification candidates as catalog queries
- [x] 6.3 Embedding repository, including the `tracks needing embeddings` work queue returning `AudioSource`
- [x] 6.4 Features repository, including the `tracks needing features` work queue
- [x] 6.5 Modeling repository: `models` and `label_readiness`
- [x] 6.6 Lab repository: `tempo_reference`, `holdout`, `audit_subset` behind the `lab` feature
- [x] 6.7 Unit of work: ingest writes embeddings and file hash through two repositories in one transaction; remove the implicit `UPDATE tracks` from the embedding write
- [x] 6.8 Delete `store.rs`

## 7. Modeling Services

- [x] 7.1 Introduce `TrainedModel` with `ensure_compatible`, `threshold_for`, `predict`; persist and load it whole
- [x] 7.2 Typed `ModelError` / `TrainingError` for the cases listed in the `library-api` spec
- [x] 7.3 Extract `TrainModel` returning `TrainOutcome`; `cli/train` only presents it
- [x] 7.4 Extract `ClassifyTracks` returning `ClassifyReport` (assignments, gated labels, attributions); predictions written through catalog
- [x] 7.5 Extract `AssessReadiness` and `SuggestCandidates`
- [x] 7.6 Move `EvalReport::print` and all remaining output into `cli/presenters`

## 8. Remaining Use Cases and Progress

- [x] 8.1 Define the `Progress` trait with a no-op implementation and an `indicatif` implementation in `cli`
- [x] 8.2 Extract `IngestTracks` and `AnalyzeTracks` taking `&dyn Progress`; check cancellation between tracks
- [x] 8.3 Add tests: progress advances per track; cancelled ingest persists only complete tracks and resumes cleanly
- [x] 8.4 Extract `ImportLibrary`, `SearchLibrary`, `FindDuplicates`, `ListTracks` returning reports
- [x] 8.5 Verify no `println!`/`eprintln!` remains outside `cli/`

## 9. Module Layout and Public Surface

- [x] 9.1 Move files into `catalog/`, `signal/`, `embedding/`, `features/`, `modeling/`, `search/`, `cli/` with `git mv` in move-only commits
- [x] 9.2 Move `ANALYZER_VERSION` → `embedding::VERSION` and `FEATURE_VERSION` → `features::VERSION`; delete `analyzer.rs`
- [x] 9.3 Add the `Library` facade; reduce `lib.rs` to the facade, use-case types and reports; make internals `pub(crate)`
- [x] 9.4 Update integration tests and examples to the new paths

## 10. Verification

- [x] 10.1 Full test suite passes; `cargo check --bin curria` and `cargo check --examples --features lab` are warning-free
- [x] 10.2 Diff CLI output against the task 1.1 capture; the only differences are the candidate-selection fix and whitespace
- [x] 10.3 Confirm no module outside `catalog` reads catalog columns other than `id`, `path`, `duration_secs`
