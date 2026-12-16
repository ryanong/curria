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

## Risks / Trade-offs

- [Suggestions flicker while the user works] → Screens keep the song in front of the user unchanged; only what comes next moves.
- [The half target is a guess, as there are no partly ratings to measure] → Revisit once at least 50 exist. It is one constant.
- [A quick verdict near the bar changes between updates] → The stable group removes the largest cause. The verdict always shows the figures behind it.
- [Leaving out unrated suggestions lowers accuracy] → Task 1.2 decides. If it does, stop and bring the figures to the user before going on.

## Migration Plan

The migration adds the column that marks a quick model, and lets a stored verdict have no learning curve, which is required today. The first update after it replaces nothing and leaves full models in place. Going back means running `curria train` with the previous version.
