## 1. Schema and migration

- [x] 1.1 Add a migration step creating `label_events` and `track_labels` (`PRIMARY KEY (track_id, label)`, `provenance` CHECK, `fit` CHECK 1–5 or NULL); the step drains and drops legacy `labels`
- [x] 1.2 Add a Modeling migration step creating `label_scores` (cascade from `tracks` and `models`) and adding `models.trained_as_of`
- [x] 1.3 Convert manual rows to `original`/4 with a `migration` event at `created_at`; convert predicted rows to unrated `suggested` rows plus scores under the latest model; swap tables; emit a count notice
- [x] 1.4 Test the migration on a fixture DB covering manual-only, predicted-only, both-on-one-pair, and no-model cases, and test that re-running it is a no-op

## 2. Catalog label model

- [x] 2.1 Replace `LabelSource` with `Provenance` and an optional `Fit` (validated 1–5) in `catalog::labels`; add `role(fit) -> Option<Example>`
- [x] 2.2 Implement the catalog verbs `seed`, `assign`, `rate`, `suggest`, `withdraw_unrated_suggestion`, each writing the row and its event in one transaction
- [x] 2.3 Add review status (from latest event source) and `fits_as_of(at)` reads
- [x] 2.4 Remove `assign_manual`, `propose_prediction`, `clear_predictions`; update `labels_for`/`tracks_with_label` to the new row shape
- [x] 2.5 Specs: re-seed doesn't overwrite a rated row; out-of-range fit rejected; confirming an unchanged fit logs a `user` event; as-of returns the earlier fit

## 3. Scores

- [x] 3.1 Add a `ScoreRepository` in modeling to record and read scores per (track, label, model), with the provisional flag
- [x] 3.2 Add a coverage query: pairs scored / not scored by a given model
- [x] 3.3 Add the latest-score read used by `list` and listing filters

## 4. Classification

- [x] 4.1 Rewrite `ClassifyTracks::run` to record every label's score, then `suggest` above threshold
- [x] 4.2 Make `--all` re-score and withdraw unrated suggestions now below threshold, never touching rated rows
- [x] 4.3 Move provisional handling to scores; exclude unrated provisional suggestions from default listings
- [x] 4.4 Update classify specs and the report (counts of new suggestions per label)

## 5. Training

- [x] 5.1 Seed CSV/folder imports through `seed` in `train_model`
- [x] 5.2 Replace `manual_training_set` with `training_set(as_of)` returning positives and negatives from fit
- [x] 5.3 Feed explicit negatives into the BCE targets; keep implicit negatives for unrated labels
- [x] 5.4 Add `--as-of` to `curria train`; persist `trained_as_of`
- [x] 5.5 Tests: rejected track trains as a negative; fit-3-only track excluded; `--as-of` uses historical fit

## 6. Readiness, search, CLI

- [x] 6.1 Candidate suggestion: exclude any track with a fit for the label; similarity over fit ≥ 4 examples
- [x] 6.2 Search `--label`: match fit ≥ 4 or an unrated suggestion
- [x] 6.3 Add `curria label <track-path> <label> [--fit N]` (assign or rate)
- [x] 6.4 Update `list` presenters to show provenance, fit, review status, and latest score

## 7. Wrap-up

- [x] 7.1 Run the full test suite and `cargo clippy`; fix regressions
- [ ] 7.2 (blocked: no library DB on this machine) Run the migration against a copy of the real library DB and check the notice counts match the old label counts
