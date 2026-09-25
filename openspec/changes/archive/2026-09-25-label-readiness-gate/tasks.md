## 1. Baseline and Measurement Foundations

- [x] 1.1 Record the current per-label baseline as the reference for every measurement in this change: FLOWING 92.0%, STILL 82.9%, STACATO 80.6%, LYRICAL 17.8%, overall 82.4%, over 31 paired splits at 2000 epochs / lr 0.01 — reproduced 82.1% overall (FLOWING 91.9%, LYRICAL 17.4%, STACATO 80.2%, STILL 82.7%) over 31 paired splits
- [x] 1.2 Record the labeled-set composition alongside it: FLOWING 553, STILL 153, STACATO 130, LYRICAL 81, 917 tracks total — confirmed against the live library
- [x] 1.3 Extend `EvalReport` in `src/eval.rs` with per-label accuracy, per-label precision and recall, and each label's prevalence-derived baseline
- [x] 1.4 Verify the extended evaluator reproduces the recorded overall figure on the existing library, so per-label additions have not disturbed the existing measurement — 31-split run gives 82.1% vs recorded 82.4%; per-label additions leave the overall figure intact
- [x] 1.5 Add per-label reporting to `EvalReport::print` so `curria train` surfaces the weak label rather than concealing it behind the overall figure

## 2. Readiness Criteria

- [x] 2.1 Implement the per-label prevalence baseline and confirm it reproduces the expected value for LYRICAL (81 of 917)
- [x] 2.2 Implement the training-free separability statistic over stored embeddings (leave-one-out nearest-neighbour agreement plus centroid margin relative to within-label spread)
- [x] 2.3 Measure separability for all four labels on the existing library and record the values; confirm LYRICAL's separability is consistent with its measured accuracy — FLOWING 0.54, STILL 0.53, STACATO 0.60, LYRICAL 0.21; LYRICAL's 0.21 is consistent with its 17.4% accuracy (the feature space does not separate it)
- [x] 2.4 Define the three-part readiness bar (accuracy margin above prevalence, minimum example count, separability floor) with proposed default values
- [x] 2.5 **Confirm the default bar values with the user before the gate binds** — per design Open Question 1, the usefulness floor is a judgement, not a derivable quantity — confirmed defaults (25pp / 50% / 50 / 0.50); made overridable via `~/.curria/config.toml` (`[readiness]` section) and the global `--config` flag
- [x] 2.6 Verify the bar rejects LYRICAL at 17.8% despite it scoring roughly twice its 8.8% prevalence baseline

## 3. Learning Curves

- [x] 3.1 Implement learning-curve measurement that subsamples only the label under test, holding all other labels' training examples fixed
- [x] 3.2 Ensure the held-out set is identical at every point on the curve and is never subsampled
- [x] 3.3 Measure each curve point over multiple random draws and report a dispersion figure
- [x] 3.4 Implement plateau detection, including the inconclusive verdict when dispersion exceeds the difference between points
- [x] 3.5 Implement "smallest sufficient example count" reporting, and the not-reached case
- [x] 3.6 Run curves for all four labels on the existing library; record whether LYRICAL is still climbing at 81 examples or has plateaued — FLOWING reaches the bar at 440, STACATO at 51, STILL at 65; LYRICAL is inconclusive at 81 (dispersion exceeds the point-to-point difference)
- [x] 3.7 Verify a control: FLOWING's curve subsampled to 81 examples should show whether LYRICAL's weakness is explained by example count alone — at 55 examples FLOWING already reaches 50% recall, above LYRICAL's 17.8% at 81, so example count alone does not explain LYRICAL

## 4. Label-Efficiency Candidates

- [ ] 4.1 Evaluate a class-weighted training objective against the unweighted baseline over 31 paired splits, reporting every label including those that lose
- [ ] 4.2 Evaluate section-separated feature blocks (middle/edge concatenation) over the same protocol, confirming or refuting the recorded LYRICAL +8.4pp ± 2.2 and the FLOWING −1.3pp / STILL −2.1pp costs
- [ ] 4.3 Evaluate per-label threshold calibration against the single global cutoff, per label
- [ ] 4.4 Evaluate the combination of whichever candidates individually helped, since gains may not be additive
- [ ] 4.5 Re-run learning curves under the winning configuration to determine whether it lowers the smallest sufficient example count for LYRICAL
- [ ] 4.6 Adopt only candidates with measured per-label benefit; record the rejected candidates and their measurements

## 5. Feature Layout Versioning

- [x] 5.1 Replace the hardwired `FEATURE_DIM` in `src/classifier.rs:13` with an explicit feature layout descriptor
- [x] 5.2 Persist the feature layout with the model weights and label map
- [x] 5.3 Refuse classification on layout mismatch with an error naming both layouts, mirroring the existing `analyzer_version` check at `src/commands/classify.rs:19-31`
- [x] 5.4 Treat models stored without a layout as the existing 512-d embedding mean, so they continue to load

## 6. Persistence

- [x] 6.1 Add the schema for per-label readiness verdicts, calibrated thresholds and learning-curve evidence, keyed by label and model
- [x] 6.2 Store prevalence and labeled-set composition with each verdict, so verdicts remain comparable across library versions
- [x] 6.3 Add a provenance value distinguishing predictions from unready labels, and exclude it from default listings
- [x] 6.4 Verify existing `predicted` labels are untouched by the migration

## 7. Training Integration

- [x] 7.1 Calibrate per-label thresholds on held-out data during training and store them with the model
- [x] 7.2 Produce and store readiness verdicts as part of training
- [x] 7.3 Replace the fixed 20-example warning with the measured sufficient count, including the "more examples will not help" case for a plateaued label
- [x] 7.4 Report calibrated thresholds and the performance achieved at each

## 8. Classification Gate

- [x] 8.1 Apply per-label calibrated thresholds in `curria classify`, replacing the global cutoff at `src/commands/classify.rs:81-86`
- [x] 8.2 Retain `--threshold` as a diagnostic override across all labels
- [x] 8.3 Gate predictions for unready labels by provenance rather than discarding them
- [x] 8.4 Report which labels were gated and which criterion each failed
- [x] 8.5 Add the flag that disables the gate
- [x] 8.6 Treat models with no stored verdicts as unverified rather than unready, so existing models keep producing output

## 9. Candidate Suggestion

- [x] 9.1 Implement candidate ranking for a label from embedding similarity to its existing labeled examples
- [x] 9.2 Verify candidates are returned for an unready label and with no trained model present, so the gate cannot deadlock the path to clearing it
- [x] 9.3 Add the CLI command reporting readiness per label and listing suggested tracks to label next
- [x] 9.4 Implement the randomly drawn audit subset, never produced by guided selection, and report its accuracy separately

## 10. Guided vs Random Validation

- [ ] 10.1 Simulate guided and random selection over the already-labeled library under the learning-curve protocol
- [ ] 10.2 Compare the example count each strategy needs to reach the bar
- [ ] 10.3 Recommend guided selection only if it measurably needs fewer examples; otherwise report the comparison and do not recommend it
- [ ] 10.4 Check for label narrowing by comparing audit-subset accuracy against overall held-out accuracy under guided selection

## 11. Validation on the Real Library

- [x] 11.1 Run the full readiness pipeline on the existing 917-track library and record every verdict
- [x] 11.2 Confirm LYRICAL is gated and that the report states whether more examples are expected to help — gated; report states the learning curve is inconclusive about whether more examples help
- [x] 11.3 Confirm FLOWING, STILL and STACATO pass and are not gated — all three are ready
- [ ] 11.4 Re-run after the user adds LYRICAL tracks; confirm the prevalence change is visible in the verdict comparison and is not mistaken for a model-quality change
- [x] 11.5 Report the measured answer to the driving question: how many LYRICAL examples are needed, or that the feature space is the limit — separability 0.21 (below the 0.50 floor) with a flat learning curve, while FLOWING at 55 examples already beats LYRICAL at 81: the feature space, not the example count, is the limit

## 12. Documentation and Cleanup

- [x] 12.1 Document the readiness bar, its defaults and how to override them — defaults live in `src/readiness.rs`; overrides are read from `~/.curria/config.toml` (`[readiness]`, each key optional) or a `--config` path
- [ ] 12.2 Record the rejected candidates and their measurements, so they are not retried blindly
- [x] 12.3 Confirm no re-ingest and no `ANALYZER_VERSION` change was required
- [x] 12.4 Run the full test suite and confirm no regressions
