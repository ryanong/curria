## Context

`labels` today holds `UNIQUE(track_id, label, source)` rows with `source ∈ {manual, predicted}`, a `confidence`, and a `provisional` flag. The only way labels enter is `train`'s CSV or folder import, which calls `CatalogRepository::assign_manual`. `classify` writes rows only for scores above threshold (`propose_prediction`, declined if any row exists), and `--all` deletes every prediction first. `assign_manual` resets `created_at` on conflict, so a label's date is not reliable either.

The catalog owns `labels`, and other contexts write label rows only through named catalog verbs. This design keeps that rule.

## Goals / Non-Goals

**Goals**
- One row per (track, label) that holds provenance and a 1–5 fit.
- A history that supports training as of a date and measuring label drift.
- Per-model scores that support "has this model scored this pair" and measuring model drift.
- Negatives in training.

**Non-Goals**
- A drift report command. The data comes first, because it can't be recovered retroactively.
- An interactive review UI. A minimal CLI command for setting a fit is in scope.
- Weighting 5s above 4s in the loss. Fit is binarized for now.

## Decisions

### Three tables, split by who writes them

```
track_labels  (catalog)   track_id, label, provenance, fit?, PRIMARY KEY (track_id, label)
label_events  (catalog)   id, track_id, label, fit, source, at          -- append-only
label_scores  (modeling)  track_id, label, model_id, score, provisional,
                          scored_at, PRIMARY KEY (track_id, label, model_id)
models        (+ trained_as_of)
```

- `track_labels` and `label_events` hold human-scale data: judgments and their history. The catalog owns both.
- `label_scores` is model-scale (tracks × labels × models), and the modeling context owns it. It's keyed on `model_id` with `ON DELETE CASCADE` from both `tracks` and `models`.
- **Alternative:** score columns on the `labels` row. Rejected, because it keeps only the latest score (losing model drift), forces a row for every pair, and makes modeling write into the catalog's table.
- **Alternative:** scores as events in `label_events`. Rejected, because every `classify` run would append tracks × labels rows to the decision log.

### The table is `track_labels`, not a rebuilt `labels`

The first migration step creates the legacy `labels` table on every open, and existing steps are never edited. So the graded rows live in a new `track_labels` table. The conversion step drains whatever `labels` holds and drops it on every open. On a converted database that table is empty, so this costs nothing.

### `track_labels.fit` is a projection of `label_events`

A row's `fit` always equals its latest event's fit. Both are written in one transaction by catalog verbs. There is no free-form `UPDATE`.

- **Alternative:** derive `fit` from the log on every read. Rejected, because every list, search, and training query would need a window query.

The as-of reconstruction is the only reader that queries the log directly: the latest event per pair with `at ≤ T`.

### Catalog verbs replace the current label API

| Old | New |
|---|---|
| `assign_manual(track, label)` | `seed(track, label)`: insert `original`/4 and a `seed` event if no row exists, otherwise do nothing |
| — | `assign(track, label, fit = 5)`: insert `assigned`; if a row exists, set its fit (provenance unchanged) |
| — | `rate(track, label, fit)`: validate 1–5, update `fit`, append a `user` event (always, even when unchanged) |
| `propose_prediction(...)` | `suggest(track, label)`: insert `suggested` with no fit if no row exists |
| `clear_predictions(track)` | `withdraw_unrated_suggestion(track, label)`: delete a `suggested` row only when `fit IS NULL` |

`train` seeding calls `seed`. A new CLI command, `curria label <track-path> <label> [--fit N]`, calls `assign` when no row exists and `rate` otherwise. That's the minimal review entry point.

### Classify writes scores, then suggestions

For each track:
1. Record every label's score into `label_scores` under the current model.
2. Call `suggest` for each label above threshold.

With `--all`, also call `withdraw_unrated_suggestion` for each label below threshold. The old "clear every prediction" is gone, because nothing with a fit is ever deleted.

`provisional` moves from the label to the score. Listings exclude unrated suggestions whose latest score is provisional.

### Training role is a pure function of fit

`fn role(fit: Option<u8>) -> Option<Example>`: `≥4 → Positive`, `≤2 → Negative`, otherwise `None`. It lives in `catalog::labels`. `manual_training_set` becomes `training_set(as_of: Option<Timestamp>)` and returns the positives and negatives per track.

The linear head's targets stay 0/1 per label. An explicit negative brings a track into the training set it would otherwise be absent from. For labels a track has no fit for, the existing implicit-negative behavior is unchanged.

### Event source vocabulary: `seed | user | migration`

The source of the latest event decides review status (`user` = reviewed). `migration` is distinct from `seed` so that drift analysis can exclude rows whose dates are unreliable.

## Risks / Trade-offs

- [`label_scores` grows as tracks × labels × models] → At around 1k tracks × 10 labels, that's about 10k rows per model, which is negligible. If it ever matters, prune models older than the newest N, keeping the scores of any model referenced by readiness verdicts.
- [Migrated dates are lossy, because `created_at` was reset on re-assign] → Tag those events `migration` and document that drift before the migration is approximate.
- [Implicit negatives remain: a track positive for A is a negative for B unless rated] → This is unchanged behavior and out of scope. Explicit negatives make it measurable later.
- [Rejected tracks are excluded from suggestions forever] → This is intended. `curria label --fit` can re-rate them.
- [The rebuild is not reversible] → The migration step runs in a transaction. Back up the database file before upgrading, as the release notes say.

## Migration Plan

Append two steps to `infra::migrations::STEPS`: a `Modeling` step for `label_scores` and `trained_as_of`, then a `Catalog` conversion step. Both are idempotent.

1. Create `label_scores` and add `models.trained_as_of` (NULL for existing models), as a Modeling step.
2. Create `track_labels` and `label_events`.
3. For each `manual` row: insert `track_labels(original, 4)`, and an event `(4, migration, created_at)`.
4. For each `predicted` row: insert `track_labels(suggested, NULL)` if no row exists for the pair. Insert its confidence and provisional flag into `label_scores` under the latest model id. Skip the score if no model exists.
5. Drop `labels`, and emit a notice with the count when any rows were converted.

**Rollback:** restore the backup. There is no down-migration, consistent with the append-only step list.

## Open Questions

- **How should a new label be seeded outside training?** Today seeding only happens through `train --labels`/folders, which couples defining a label to training a model. A `curria seed <label> <paths…|csv>` command would decouple them. That can come later without changing the schema.
- **Should `--as-of` accept a model id** ("train on what model 3 saw") as well as a date? It's cheap to add, since it's `trained_as_of` lookup.
- **Should `list` show fit and review status by default,** or behind a flag?
