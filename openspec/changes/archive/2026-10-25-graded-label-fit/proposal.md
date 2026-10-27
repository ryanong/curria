## Why

A label today is binary and its history is lost. `labels` keeps `manual` and `predicted` rows side by side, a track the model scored below threshold leaves no trace (so "said no" and "never asked" look the same), predictions carry no model id, and re-assigning a label overwrites its date. That makes it impossible to train against the labels as they stood at an earlier date, to record that a song does *not* belong to a label, or to tell label drift (our idea of a label changing) apart from model drift (a retrain scoring the same songs differently).

## What Changes

- **BREAKING** One row per (track, label), replacing the `UNIQUE(track_id, label, source)` model with its `manual`/`predicted` sources and `provisional` flag living beside each other.
- Each row carries a **provenance**: `original` (seeded when the label was first generated), `suggested` (proposed by the model), or `assigned` (added by the user without a suggestion).
- Each row carries a user **fit** from 1–5: 5 perfect example, 4 belongs but not perfect, 3 borderline, 2 mostly not, 1 doesn't belong. Seeded rows start at 4, assigned rows default to 5, suggested rows have no fit until reviewed. Approving or rejecting a suggestion is setting its fit.
- Training reads fit: ≥ 4 positive, ≤ 2 negative, 3 and unrated excluded. **Rejected songs become negative examples** for the first time.
- An append-only **label event log** records every fit change with its source (`seed`, `user`, `migration`) and time, so the labels can be reconstructed as of any date and a row's review status is derived (unreviewed = latest event is not from the user).
- A **label score** table records the model's closeness score for every (track, label) per model, whether or not it clears the threshold. "Has this model scored this pair" becomes answerable, and re-classifying updates scores without touching fit.
- Models record `trained_as_of`, the label snapshot they were trained on. Training can target an earlier date.
- Existing manual labels migrate to `original`, fit 4, dated at their `created_at`. Existing predictions migrate to `suggested` with their confidence recorded as a score.

Out of scope: a drift report command. This change stores what drift analysis needs. The report is a follow-up.

## Capabilities

### New Capabilities
- `label-fit`: one row per track and label; provenance, the 1–5 fit scale and what each level means for training; seeding, assigning, and reviewing.
- `label-history`: the append-only event log, derived review status, reconstruction of labels as of a date, and per-model score storage.

### Modified Capabilities
- `track-classification`: classify scores every label for every track and records the scores per model; above-threshold pairs with no row become `suggested`; it never alters fit or a row the user has rated; `--all` re-scores instead of deleting predictions; `provisional` provenance moves to the score.
- `taxonomy-training`: the training set is derived from fit (including negatives) as of a date; models persist `trained_as_of`.
- `label-readiness`: a track is a candidate for a label when it has no fit for it; tracks rated ≤ 2 are not suggested again.
- `semantic-search`: `--label` matches rows with fit ≥ 4 or an unreviewed suggestion.

## Impact

- Schema: `labels` rebuilt; new `label_events` and `label_scores` tables; `models.trained_as_of`. A migration step converts existing rows, and it is not reversible.
- Code: `catalog::labels`, `catalog::repository` (label verbs), `catalog::training_labels`, `modeling::classify_tracks`, `modeling::train_model`, `modeling::suggest_candidates`, `search::search_library`, CLI `classify`, `train`, `list`, and the label assignment commands.
- Open question: the entry point for seeding a new label's initial set at fit 4 (see design).
