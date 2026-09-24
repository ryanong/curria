## Why

LYRICAL has 81 labeled examples and scores **17.8%** held-out accuracy, against FLOWING's 553 examples and 92.0%. The system reports the 82.4% overall figure and says nothing about the fact that one of its four categories is barely better than guessing — and `curria classify` publishes LYRICAL predictions at the same 0.5 threshold, with the same authority, as predictions it is actually good at.

The user is about to label more LYRICAL tracks. Labeling is the scarcest resource in this project: it is manual, slow, and the only input the model cannot recompute. The question this change answers is **how many are actually needed**, measured rather than guessed, and the corollary: a label should not be trusted for prediction until it demonstrably works, and labeling effort should stop once it does.

The existing guard is a warning at 20 examples (`taxonomy-training`, "Minimum examples warning"). That number is arbitrary, was never measured, and is advisory — the model trains and classifies regardless. At 81 examples LYRICAL passes that bar four times over while being unusable.

## What Changes

- **New `label-readiness` capability** — each label carries a measured, stored readiness verdict rather than an assumed one. A label is ready only when it clears an explicit bar; until then the system says so and declines to publish its predictions as fact.

- **Per-label learning curves replace the arbitrary 20.** Train at increasing subset sizes of a label's examples, resampled over many draws, and report accuracy as a function of example count with uncertainty. This yields the number the user actually wants: **the smallest example count at which a label reaches the bar**, and whether it has plateaued — a label still climbing justifies more labeling, a label flat at 30% does not, and that distinction cannot be made from a single accuracy number.

- **An explicit, three-part readiness bar**, because any single criterion is gameable:
  - **Accuracy** — per-label held-out accuracy MUST exceed the label's own prevalence-based chance baseline by a stated margin. Overall accuracy is not admissible evidence: FLOWING at 60% prevalence dominates it.
  - **Quantity** — a minimum example count, set from the measured learning curve rather than chosen.
  - **Separability** — a similarity/margin criterion measured directly on the embeddings (how separated a label's examples are from other labels' examples). This is available **before any training**, so it can flag "this label is not expressible in the current feature space" early, rather than after the user has labeled another hundred tracks in vain.

- **BREAKING: `curria classify` MUST NOT silently publish predictions for labels that have not met the bar.** Predictions for unready labels are either withheld or explicitly marked provisional, and the summary states which labels were gated and why.

- **Per-label confidence thresholds replace the single global `--threshold`.** One cutoff across labels of wildly different prevalence and quality is indefensible; thresholds are calibrated per label on held-out data.

- **Class imbalance handling in the training objective**, measured rather than assumed — the loss is currently unweighted BCE over a 553/153/130/81 distribution, which is a plausible cause of LYRICAL's weakness and is cheap to test.

- **Section-separated feature blocks as a measured candidate.** Splitting each track's chunks into middle and edge blocks rather than averaging them together gives LYRICAL **+8.4pp ± 2.2 se over 22 of 27 splits**, at a cost of −1.3pp FLOWING and −2.1pp STILL. It needs no re-ingest and no `ANALYZER_VERSION` bump. It is a candidate here precisely because it lowers the example count needed for the label that needs it most.

- **Guided labeling: which tracks to label next.** Rather than labeling arbitrary tracks, rank unlabeled candidates by expected information gain for the unready label. Minimising the number of labels needed is as much about *which* tracks get labeled as how many.

- **Replaces the "Minimum examples warning" requirement** with the measured figure and a binding gate.

## Capabilities

### New Capabilities

- `label-readiness`: per-label measurement of whether a label is fit for prediction — learning curves over example count, a three-part readiness bar (accuracy against per-label chance, minimum quantity, embedding separability), stored verdicts, and ranked suggestions for which tracks to label next to reach the bar with the fewest labels

### Modified Capabilities

- `taxonomy-training`: the arbitrary 20-example warning is replaced by a measured, per-label readiness verdict; training MUST report per-label accuracy against each label's own chance baseline, not only overall and stratified figures; the training objective gains measured class-imbalance handling
- `track-classification`: the single global `--threshold` becomes per-label calibrated thresholds; classification MUST respect the readiness gate and MUST report which labels were withheld and why

## Impact

- **Schema**: new table storing per-label readiness verdicts, calibrated thresholds and the learning-curve evidence behind them, keyed by label and model version.
- **`src/eval.rs`**: per-label accuracy and per-label chance baselines are needed as first-class outputs; `EvalReport` currently carries overall, format- and duration-stratified figures only. `train_and_evaluate_seeded` already exists and supports the repeated resampling the learning curves require.
- **`src/classifier.rs`**: loss function gains optional class weighting; `FEATURE_DIM` is currently hardwired to `EMBEDDING_DIM` (512) and must accommodate the section-block feature layout if that candidate wins.
- **`src/commands/train.rs`**: emits readiness verdicts and learning curves; calibrates per-label thresholds.
- **`src/commands/classify.rs`**: enforces the gate; per-label thresholds replace the global cutoff at `src/commands/classify.rs:81-86`.
- **CLI**: a command to report readiness and to list suggested tracks to label next.
- **No re-ingest and no `ANALYZER_VERSION` change.** Every measurement here runs on stored embeddings, so this change is independent of `accelerate-audio-analysis` and can proceed in parallel.
- **Relationship to `computed-audio-features`**: that change argues CLAP is weak on articulation, which is the likely ceiling on LYRICAL. This change does not attempt to raise that ceiling — it measures where the ceiling is and stops the user spending labels against it. The separability criterion here produces exactly the evidence needed to justify that change.
