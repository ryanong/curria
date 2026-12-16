## Context

Timed on a copy of the library (917 tagged songs, 4 tags): `curria train` took 43.6 seconds and fit 102 models. The held-out evaluation took about 0.9 seconds and the final model about 0.5. Everything between was learning curves: 4 tags × 5 sizes × 5 draws.

`deterministic_split` orders samples by a hash of their *position*. The same songs always split the same way, but one more song shifts the positions after it.

## Goals / Non-Goals

**Goals:**
- A rating changes suggestions within a few seconds, without the user doing anything.
- Verdicts move because the evidence moved, not because the test group was redrawn.

**Non-Goals:**
- Updating the model from one answer alone. Every update fits from scratch, so the same ratings always give the same model.
- Making LYRICAL ready. The full check reports it has plateaued.
- Changing the readiness bar.

## Decisions

**Partly is fit 3, with a target of 0.5.** The scale, the history and the storage already support it, and binary cross-entropy accepts a target between 0 and 1. In the app, Yes saves 5, Partly 3 and No 1. Existing ratings of 4 stay a full yes. Alternative: a separate "partly" field. It would be a second way to say what the fit already says.

**Partly teaches but does not measure.** A partly song is left out of that tag's recall, precision, separability and example count, because neither answer is wrong for it. So only Yes counts towards the 50 examples a tag needs.

**Unrated suggestions are left out for that tag.** Each training pair gets a weight of 1 or 0, and the loss ignores pairs with weight 0. A suggestion is curria's own guess that the song *does* fit, so training it as a no works against itself. Songs with no row at all stay a no; without them a tag would have almost no negatives. Task 1.2 measures this before it is kept.

**Two kinds of training run.** `TrainOptions` gains a check: quick or full. Quick runs the held-out evaluation, thresholds, separability and verdicts, and skips the curves. `curria train` stays full. A quick verdict shows the trend and sufficient count from the last full check, with its date.

**The held-out group is chosen by identity.** A song is held out when a hash of its key falls in the first fifth of the range. The key is the title-and-artist fingerprint that deduplication already uses, or the track id when there is none, so copies land on the same side and cannot leak from training into the test. The group is then about a fifth rather than exactly a fifth.

**Wait, then restart.** The app starts an update two seconds after the last rating. A new rating cancels an update that is still fitting, through the existing progress reporter. The update uses its own worker and library, so a long ingest does not hold it up. SQLite's busy timeout already covers the writes.

**One quick model at a time.** Saving a quick model removes the previous quick model with its scores and verdicts, in one transaction. Otherwise an evening of tagging would leave hundreds of models with 4,044 scores each. Full models are kept as before.

**Suggestions follow the model.** A quick update adds suggestions that now clear their threshold and withdraws unrated ones that no longer do. Ratings are never touched.

## Measurements

**Unrated suggestions as a no, or left out (task 1.2).** On a copy of the library (917 tagged songs, 225 of them with an unrated suggestion), means over ten held-out groups. Both were scored on the same rated pairs, at a 0.5 cut-off. AP is average precision, which needs no cut-off.

| Tag | Unrated | Recall | Precision | F1 | AP | Ready |
|---|---|---|---|---|---|---|
| FLOWING | as a no | 90.1% | 98.4% | 94.0% | 99.1% | 9 of 10 |
| | left out | 95.1% | 93.1% | 94.1% | 99.1% | 9 of 10 |
| LYRICAL | as a no | 23.1% | 100.0% | 36.4% | 76.1% | 0 of 10 |
| | left out | 48.7% | 95.2% | 63.6% | 80.1% | 0 of 10 |
| STACATO | as a no | 85.8% | 90.7% | 88.0% | 95.9% | 10 of 10 |
| | left out | 87.1% | 90.5% | 88.6% | 95.8% | 10 of 10 |
| STILL | as a no | 85.2% | 97.5% | 90.6% | 97.1% | 10 of 10 |
| | left out | 87.9% | 92.0% | 89.5% | 96.8% | 10 of 10 |

Leaving them out is kept. It trades about 5 points of precision for recall on FLOWING, LYRICAL and STILL. F1 is level for every tag but LYRICAL, where it rises 27 points, and no verdict changes. Scoring unrated suggestions as a no, as before this change, gives the same picture: F1 moves by less than a point except for LYRICAL, which rises 12.

These precision figures are higher than the old ones mostly because the suggestions, the hardest songs to call, no longer count as mistakes.

**Update time (task 5.1).** Release build, on a copy of the library (917 tagged songs, 1,011 scored): a quick update takes 1.9 to 2.0 seconds, from reading the ratings to refreshed suggestions. With the two-second wait, a rating changes suggestions about four seconds later. `curria train` took 53 seconds in the same session, and 60 before this change.

**`curria train` before and after.** The held-out group and the training set both changed, so the two are not measured on the same songs.

| Tag | Recall before | after | Precision before | after | Verdict |
|---|---|---|---|---|---|
| FLOWING | 86.7% | 97.9% | 86.0% | 95.9% | ready, unchanged |
| LYRICAL | 38.9% | 43.8% | 70.0% | 87.5% | not ready, unchanged |
| STACATO | 86.2% | 91.7% | 89.3% | 91.7% | ready, unchanged |
| STILL | 65.2% | 92.6% | 83.3% | 100.0% | ready, unchanged |

LYRICAL's learning curve now reads inconclusive instead of plateaued.

## Risks / Trade-offs

- [Suggestions flicker while the user works] → Screens keep the song in front of the user unchanged; only what comes next moves.
- [The half target is a guess, as there are no partly ratings to measure] → Revisit once at least 50 exist. It is one constant.
- [The same ratings can give slightly different suggestions on the next update] → A withdrawn suggestion has no row, so it trains as a no from then on, and the model shifts a little. On the real library it settled after four updates, and no verdict changed.
- [A quick verdict near the bar changes between updates] → The stable group removes the largest cause. The verdict always shows the figures behind it.
- [Leaving out unrated suggestions lowers accuracy] → Task 1.2 decides. If it does, stop and bring the figures to the user before going on.

## Migration Plan

The migration adds the column that marks a quick model, and lets a stored verdict have no learning curve, which is required today. The first update after it replaces nothing and leaves full models in place. Going back means running `curria train` with the previous version.
