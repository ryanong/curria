## Context

This change depends on `eliminate-feature-confounds`, which establishes two things it relies on:

1. **The coverage-by-construction rule** (that change's design D1): a feature may enter the classifier only if it is available for every file by construction. Computed audio features satisfy this — audio is always present. This is the rule that makes this change possible at all.
2. **A trustworthy baseline.** That change installs a leak test plus format-stratified and duration-stratified evaluation, and reports a confound-free accuracy figure. Without it, any improvement claimed here would be unattributable.

It also inherits a reference set. That change explicitly retains 186 tag BPM values and 166 Traktor beatgrids as validation data rather than discarding them, which means the tempo estimator can be measured rather than trusted.

The library being served is 1011 tracks, 113 hours, durations 110s–4294s, spanning afro-house, downtempo electronica, Konnakol and taiko percussion, and ambient drone. That range is important: tempo is well-defined for some of it and genuinely undefined for the rest.

## Goals / Non-Goals

**Goals:**
- Produce a full feature record for every track, with 100% coverage by construction
- Represent undefined values honestly — a track with no pulse must not receive a fabricated tempo
- Make octave ambiguity explicit rather than silently resolved
- Validate the tempo estimator against retained tag data before trusting it
- Extend the classifier with computed features and demonstrate improvement against the confound-free baseline
- Make tempo, key and dynamics filtering meaningful across the whole library rather than the 18% that carry tags
- Share one STFT across all estimators

**Non-Goals:**
- Beat grids or cue points for DJ software export
- Improving LYRICAL
- Content-aware chunk placement
- Source separation
- Replacing or deleting tag values
- Fine-tuning CLAP

## Decisions

### D1: One analysis pass, one shared STFT

All estimators consume a single STFT of the decoded audio, computed once.

```
  decode ──▶ STFT ──┬──▶ mel filterbank ──▶ CLAP embedding (existing)
                    ├──▶ tempogram ───────▶ tempo candidates, confidence, stability
                    ├──▶ chroma ──────────▶ key sequence, mode, modulations
                    ├──▶ HPSS ────────────▶ harmonic/percussive ratio
                    ├──▶ onset envelope ──▶ onset rate, attack sharpness
                    └──▶ band energies ───▶ centroid, rolloff, flatness, low-end
```

Decode dominates cost, so the analysis pass should reuse the decode already performed during ingest rather than decoding a second time.

`src/mel.rs` already computes a correct STFT (1024-point periodic Hann, hop 480, reflect padding) for the CLAP front-end. That transform is exposed rather than duplicated.

**Important asymmetry with the embedding path**: the CLAP embedding is computed from 4–16 sampled 10-second chunks, whereas tempo and key analysis want the *whole* track — a tempogram over 40 seconds of a 10-minute track is a poor estimate, and modulation counting is meaningless without continuity. So the analysis pass operates on full decoded audio at a coarser resolution, not on the embedding chunks.

### D2: Tempo as ranked candidates, not a single number

Output is `tempo_candidates`: an ordered list of `{bpm, strength}` rather than one value.

Octave ambiguity is not an estimator defect to be hidden; it is a genuine property of the signal. A half-time 70 BPM track is legitimately also 140 BPM, and which one a DJ "means" is contextual. Storing both with strengths lets consumers decide, and lets validation measure octave-corrected agreement separately from raw agreement.

This library has real polyrhythmic content (Konnakol, taiko, layered afro percussion) where multiple tempos are simultaneously valid, not merely ambiguous.

Alternatives considered:

| Option | Why rejected |
|---|---|
| Single BPM value | Discards genuine ambiguity; forces an arbitrary octave choice that will be wrong for a meaningful fraction |
| Single value + confidence | Confidence conflates "no pulse" with "pulse at an ambiguous octave" — very different situations |
| Full tempogram stored | Large, and consumers have no use for the full curve |

### D3: Pulse absence is represented, not imputed

`beat_confidence` is a first-class output, and `tempo_candidates` MAY be empty.

Evidence this is necessary: 139 of 153 STILL tracks carry no BPM tag. That is not an oversight in the user's tagging — drones, singing bowls and field recordings have no tempo. An estimator that emits a number for every input would fabricate values for roughly 15% of the library, precisely in the folder where a fabricated number is most misleading.

`beat_confidence` is arguably the more valuable output than tempo itself for this taxonomy, since "has no detectable pulse" is close to definitional for STILL versus everything else.

Consumers must handle empty tempo. For the classifier this means an explicit representation of "no pulse" rather than a sentinel BPM — the same sentinel problem the prior change exists to eliminate, so it must not be reintroduced here in a new guise. The representation should be a genuine feature (`beat_confidence` near zero) rather than a magic tempo value.

### D4: Estimator validation gates classifier integration

Before any tempo feature is wired into the classifier, the estimator is measured against the retained reference set:

| Metric | Meaning |
|---|---|
| octave-corrected agreement | within tolerance allowing ×2 and ÷2 — the figure that matters |
| raw agreement | exact felt-tempo match |
| octave error rate | how often the estimate is exactly half or double |
| per-folder breakdown | where the estimator fails, by content type |

The reference set is itself imperfect and provenance-skewed — it is 100% non-m4a, and mostly grid-locked house, which is the easy case. So agreement on it is a **necessary but not sufficient** check: strong agreement does not prove the estimator works on drone or polyrhythmic material, for which no ground truth exists. Weak agreement, however, is disqualifying.

This asymmetry must be stated in the validation report so a high agreement figure is not over-read.

### D5: Standardization fit on the training split only, persisted with the model

Computed features have wildly different scales (BPM in the tens-to-hundreds, ratios in [0,1], LUFS negative). They are standardized before entering the linear head.

Standardization statistics MUST be computed on the training split only and persisted alongside the model weights, so the identical transform applies to new tracks at classification time. Fitting on the full dataset would leak held-out distribution information into training.

### D6: Computed values win for filtering; both shown for display

Settled previously. Filtering uses computed values exclusively, giving uniform semantics across all 1011 tracks. Display shows both where available, marked by provenance, so the user can see that Traktor says 125 and the estimator says 62.5 — which is informative rather than embarrassing.

`--bpm-min/--bpm-max` switch to computed values. This is a behaviour change: the same query will return different results than before, because it now considers 1011 tracks rather than 186.

### D7: `audio_features` as a separate table, versioned

A table keyed by `track_id` rather than columns on `tracks`, because these are derived values with a version and a recomputation story, whereas `tracks` holds imported facts.

`analyzer_version` extends to cover feature rows, so changing an estimator invalidates stored features and triggers recomputation on the next run — the same mechanism the prior change introduces for embeddings.

### D8: Feature selection is empirical, and additions are measured one group at a time

The proposal lists many features. Adding them all at once repeats the attribution mistake this pair of changes exists to avoid — if accuracy moves, we would not know which group caused it.

Features are therefore integrated in groups, each with a measurement:

1. tempo + `beat_confidence` + `onset_rate` (the articulation axis, highest expected value)
2. `hpss_ratio` + `attack_sharpness`
3. dynamics (`lufs`, `crest_factor`, `dynamic_range`)
4. key + `mode` + `modulation_count`
5. spectral + `stereo_width`

A group that does not improve held-out accuracy is still stored for search and display, but is not retained in the classifier feature vector. Storage and model input are separate decisions.

## Risks / Trade-offs

- **The estimator may be worse than the tags it replaces on the subset that has tags.** → Expected, and not disqualifying. Per the prior change's design, coverage dominates per-track precision for a model feature. The validation report should state both figures plainly rather than obscuring the comparison.

- **No ground truth exists for the hard cases.** Drone, polyrhythm and free-time material has no reference tempo, and that is exactly where the estimator is weakest. → Accept that validation is partial. Lean on `beat_confidence` to abstain rather than guess, and spot-check hard cases manually against user judgement.

- **Fabricated values could re-introduce a sentinel.** Any "default" tempo for pulseless tracks is precisely the failure mode the prior change removes. → Enforced by design D3 plus a test asserting no constant-value imputation appears in the feature vector.

- **Feature scales and outliers.** A 4294-second ambient track and a 110-second edit produce very different feature distributions; outliers can dominate a linear head. → Standardize per D5, and consider robust scaling for heavy-tailed features.

- **Adding many correlated features to a linear head on 917 examples risks overfitting.** `onset_rate`, `hpss_ratio` and `attack_sharpness` are likely highly correlated. → Integrate in groups per D8, watch the train/held-out gap, and consider regularization, which the current head lacks entirely.

- **Analysis cost on top of an already-doubled ingest.** → Share the decode with ingest. Report the one-time cost. Keep the pass resumable and version-gated.

- **Search behaviour changes silently.** `--bpm-min/--bpm-max` will return different results. → Note it in the change as user-visible, and mark provenance in output so the shift is legible.

## Migration Plan

1. Add `audio_features` and extend `analyzer_version` coverage to feature rows.
2. Implement estimators and run the analysis pass over the library. No classifier change yet.
3. Publish the validation report against the 186 tag BPMs and 166 Traktor beatgrids (D4).
4. Only if validation passes, integrate feature groups into the classifier one at a time, measuring after each (D8).
5. Switch search filters to computed values, marking provenance in display.
6. Rollback: feature rows can be dropped and the classifier reverted to embedding-only, which is exactly the state left by `eliminate-feature-confounds`. That makes rollback clean and is another reason to sequence the two changes rather than merging them.

## Open Questions

- What tolerance defines "agreement" against tag BPM? ±2% is conventional, but Traktor values may be rounded, which would inflate apparent error.
- Should `beat_confidence` be calibrated to something interpretable, or left as a raw estimator score? Calibration needs labelled pulse/no-pulse examples, which do not currently exist — though the STILL folder is a reasonable proxy.
- Should the analysis pass cover the whole track or a long contiguous excerpt? Whole-track is more correct for modulation counting but costs materially more on a 71-minute file.
- Does `key_sequence` need a storage cap? A 71-minute track at one window per few seconds produces a long sequence; a summarized form may be sufficient.
- Is a vocal-presence proxy worth including given LYRICAL is explicitly out of scope? It may still help FLOWING versus STILL.
