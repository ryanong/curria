## Context

The library holds 917 manually labeled tracks: FLOWING 553, STILL 153, STACATO 130, LYRICAL 81. Held-out per-label accuracy over 31 paired splits is FLOWING 92.0%, STILL 82.9%, STACATO 80.6%, **LYRICAL 17.8%**. Overall is 82.4%, a figure dominated by FLOWING's 60% prevalence.

Two facts set the shape of this change:

**Re-pooling cannot fix it.** A prior experiment re-pooled the stored per-chunk embeddings nine ways and re-ingested the library twice under alternative chunk placements. Every alternative lost: doubling the chunk budget −0.55pp ± 0.26, concentrating the same budget in the track's middle −0.71pp ± 0.33. The one exception was label-specific — keeping middle and edge chunks as *separate feature blocks* rather than averaging them gave LYRICAL +8.4pp ± 2.2 (22 of 27 splits) while costing FLOWING −1.3pp and STILL −2.1pp. So LYRICAL's weakness is not a sampling problem, and the remedies available are (a) more examples, (b) a feature layout that suits it, (c) an objective that does not ignore it.

**The current guards do not guard.** `taxonomy-training` warns below 20 examples — LYRICAL clears that four times over. `curria classify` applies one global threshold (`src/commands/classify.rs:81-86`) and writes LYRICAL predictions into the database with the same `predicted` source and the same authority as FLOWING's. A user reading `curria list` cannot tell that one of these columns is near-worthless.

The user is about to label more LYRICAL tracks. Labeling is the only input that cannot be recomputed, so the design goal is to spend as few labels as possible and to know when to stop.

The measurement apparatus already exists and is trustworthy: `eval::train_and_evaluate_seeded` supports repeated seeded splits, and the experimental harness reproduced the production evaluator to **0.0pp** on three check splits.

## Goals / Non-Goals

**Goals:**

- Measure, per label, how held-out performance varies with the number of examples of that label — enough to state the smallest count that reaches a stated bar, and whether the curve has plateaued.
- Define a readiness bar that is honest about a rare label: one that LYRICAL at 17.8% fails.
- Prevent unready labels from being published as though they were reliable.
- Reduce the number of labels needed, via per-label thresholds, class weighting, section-block features, and guided selection of what to label next — each adopted only if measured to help.
- Distinguish **"needs more data"** from **"the feature space cannot express this label"**, since only the first is worth labeling against.

**Non-Goals:**

- Changing the encoder, chunk placement, or `ANALYZER_VERSION`. Settled by measurement; see Context.
- Raising the representational ceiling on articulation — that is `computed-audio-features`. This change measures where the ceiling is.
- Multi-annotator agreement, label taxonomy revision, or re-adjudicating existing labels.
- Automating labeling. The system proposes candidates; the user decides.

## Decisions

### D1: Subsample only the label under test, never the held-out set

Learning curves are produced by training on progressively larger random subsets of **one label's positive examples**, holding every other label's examples fixed, and evaluating on a held-out set that is **never subsampled**.

Alternatives rejected:
- *Subsample all labels proportionally* — measures "what if the library were smaller", not "what if LYRICAL had more examples". It cannot answer the user's question.
- *Shrink the test set alongside the training set* — the metric would then change meaning at every point on the curve, and small test sets at the low end would swamp the signal with variance.

Holding the held-out set fixed means every point on the curve is measured against the same yardstick, so the curve's *shape* — the thing that says "plateaued" or "still climbing" — is interpretable.

### D2: The bar must beat usefulness, not merely chance

This is the subtle one. LYRICAL's prevalence is 8.8%, so a predictor that guessed at random in proportion would score about 8.8% recall. LYRICAL scores 17.8% — **twice chance**. A naive "beats chance" gate would pass it, which is precisely the wrong answer.

Therefore the accuracy criterion is a **margin above the label's own prevalence baseline**, with the margin set as an absolute usefulness floor rather than a significance test. Statistical significance and practical usefulness diverge sharply for rare labels, and it is usefulness the user cares about.

The gate also evaluates **precision alongside recall**. Recall alone is trivially gamed by a label that fires constantly; precision alone by one that fires almost never. Both are reported; the composite decision uses both.

### D3: Separability is measured on embeddings, before any training

A cheap, training-free statistic over the stored embeddings — how well a label's examples separate from other labels' (e.g. leave-one-out nearest-neighbour agreement, and centroid margin relative to within-label spread).

This exists to answer the question that saves the most labeling effort: **is this label even expressible in the current feature space?** If LYRICAL's examples are not separable from FLOWING's in CLAP space, then no quantity of additional LYRICAL tracks will help, and the user should be told that *before* labeling a hundred more rather than after. It is also the evidence that would justify `computed-audio-features`.

### D4: Unready predictions are marked, not deleted

Predictions from unready labels are written with a distinct provenance (a provisional source or flag) rather than silently dropped, and excluded from default listings.

Alternative rejected: *discard them*. Dropping loses the information needed to debug why a label is failing and makes the gate's effect invisible. Marking keeps the data inspectable while preventing it from being mistaken for fact. `curria classify` reports which labels were gated and on which criterion.

### D5: The gate must never block its own escape route

A gate that withholds predictions for unready labels risks a deadlock: the user cannot find more LYRICAL tracks to label because the model that would surface them is the one being withheld.

So **candidate suggestion must not depend on a ready model.** Suggestions derive from embedding similarity to the existing labeled examples, which is available regardless of classifier quality. The gate restricts what is *published as a prediction*; it never restricts what the user can be shown as a *candidate to consider*.

### D6: Guided selection is a hypothesis, tested against random

Ranking unlabeled candidates by similarity to a label's centroid, or by classifier uncertainty, is *plausibly* more label-efficient than random draws. It is not obviously so, and it carries a specific failure mode: centroid-proximity selection returns tracks that resemble what is already labeled, narrowing the label's coverage and producing a model that is confident and wrong on the rest.

So guided selection is adopted only if a **guided-versus-random learning curve** shows it reaching the bar with fewer labels. That comparison is run on the existing library by simulating both selection strategies over already-labeled tracks, before asking the user to label anything.

### D7: Per-label thresholds and class weighting are candidates, measured on the 31-split protocol

Both are cheap and both plausibly help a rare label; neither is assumed. Each is evaluated per label, on the same paired-split protocol, and reported with FLOWING/STILL/STACATO costs alongside LYRICAL gains — because both techniques *trade* majority-class accuracy for minority-class accuracy, and that trade must be visible, not hidden inside an overall average.

### D8: Feature layout becomes explicit and versioned

`FEATURE_DIM` is hardwired to `EMBEDDING_DIM` (`src/classifier.rs:13`). Section-block features (D-candidate from Context) are 1024-d. If adopted, the layout must be persisted with the model and checked at classify time, exactly as `analyzer_version` is checked (`src/commands/classify.rs:19-31`) — a model trained on one layout applied to another silently produces garbage.

## Risks / Trade-offs

- **Learning curves at small N are noisy** → many resamples per point, and report an interval rather than a point estimate. A curve that cannot distinguish 40 from 80 examples must say so rather than invent a knee.

- **Adding LYRICAL tracks changes its prevalence, so accuracy figures are not comparable across library versions** → record prevalence and library composition alongside every readiness verdict. A LYRICAL recall that "improves" purely because LYRICAL became more common is not an improvement.

- **Tracks chosen by similarity are easier than tracks in the wild, inflating held-out estimates** → retain a randomly drawn audit subset that is never guided-selected, and report its accuracy separately. Without it, guided labeling will appear to work even when it is narrowing the label.

- **Section-block features double the input width to 1024 with 917 training examples** → overfitting risk; the measured +8.4pp already accounts for it on the current library, but it must be re-measured after new tracks arrive rather than assumed to persist.

- **A strict gate may withhold every label on a fresh or small library**, making the tool feel broken → the gate's default posture, and whether it warns or withholds out of the box, is an open question below.

- **The bar is a value judgement dressed as a measurement.** Choosing "useful" is the user's call, not a derivable quantity. The design surfaces the curve and the trade so the choice is informed; it should not pretend the threshold is objective.

## Migration Plan

1. Readiness verdicts are additive: a new table, no change to existing label or embedding data.
2. Existing trained models have no stored per-label thresholds or feature layout. They are treated as layout `embedding-mean-512` with a global 0.5 threshold, and as **unverified** rather than unready — the gate activates once a readiness run has been performed, so an existing model does not abruptly stop producing output.
3. Existing `predicted` labels in the database are left untouched. Re-running `curria classify` re-writes them under the new provenance rules.
4. Rollback: the gate can be disabled by flag, restoring current behaviour, since nothing about the stored embeddings or labels changes.

## Open Questions

1. **What is "viable"?** The accuracy floor and the margin above prevalence are the user's judgement. A defensible starting point is proposed during implementation and confirmed with the user before the gate binds.
2. **Withhold or warn by default?** D4 marks provisional predictions; whether the default posture for an unready label is to write them as provisional or to suppress them entirely needs the user's preference.
3. **Is the gate per label only, or also per label-pair?** LYRICAL may be reliable against STILL but not against FLOWING. Pairwise confusion is reported either way; whether it enters the gate is deferred.
4. **How should the bar interact with a label that is ready but has drifted** after new tracks arrive? Re-verification cadence is not settled.
