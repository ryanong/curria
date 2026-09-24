## 1. Prerequisites

- [ ] 1.1 Confirm `eliminate-feature-confounds` is complete and archived; this change's spec deltas are written against the post-archive baseline
- [ ] 1.2 Record the confound-free baseline from that change (overall, format-stratified and duration-stratified held-out accuracy) as the reference all measurements here are compared against
- [ ] 1.3 Confirm the retained reference set is queryable: 186 tag BPM values and 166 Traktor beatgrids
- [ ] 1.4 Extract Traktor beatgrid BPM values from the `id3v2_priv.TRAKTOR4` frames into a queryable form for validation use

## 2. Shared Analysis Infrastructure

- [ ] 2.1 Expose the STFT from `src/mel.rs` so estimators share one transform rather than recomputing it
- [ ] 2.2 Create `src/analysis/` module structure with one submodule per feature family (tempo, key, articulation, dynamics, spectral)
- [ ] 2.3 Decide and implement the analysis window: whole-track versus long contiguous excerpt (design open question), documenting the cost implication for the 71-minute track
- [ ] 2.4 Add the `audio_features` table keyed by `track_id`, with `analyzer_version`
- [ ] 2.5 Extend `analyzer_version` gating to cover feature rows: skip current, recompute older, no flag required
- [ ] 2.6 Wire the analysis pass to reuse the decode performed during ingest rather than decoding a second time
- [ ] 2.7 Make the analysis pass resumable and duration-weighted in its progress reporting
- [ ] 2.8 Test: every track with decodable audio receives exactly one feature record regardless of which tags its file carried

## 3. Tempo Estimation

- [ ] 3.1 Implement an onset envelope over the shared STFT
- [ ] 3.2 Implement a tempogram producing ranked `{bpm, strength}` candidates rather than a single value
- [ ] 3.3 Ensure octave relationships are represented explicitly in the candidate list rather than silently resolved
- [ ] 3.4 Implement `beat_confidence` such that pulseless material scores low
- [ ] 3.5 Implement `tempo_stability` distinguishing grid-locked from drifting material
- [ ] 3.6 Implement `onset_rate`
- [ ] 3.7 Enforce that pulseless tracks yield an empty candidate list with no default, fallback or cohort-mean tempo anywhere in the record
- [ ] 3.8 Unit test on synthetic signals: a click track at known BPM, a half-time variant, silence, and white noise
- [ ] 3.9 Test: no constant sentinel value appears in any feature record or feature vector for pulseless tracks

## 4. Tempo Validation Gate

- [ ] 4.1 Implement the validation report: octave-corrected agreement, raw agreement, octave error rate, per-label breakdown
- [ ] 4.2 Choose and document the agreement tolerance, accounting for possible rounding in Traktor-written values (design open question)
- [ ] 4.3 Document and publish the acceptance threshold for octave-corrected agreement before running the comparison, so the gate is not set after seeing results
- [ ] 4.4 Run the report against the 186 tag BPMs and 166 Traktor beatgrids
- [ ] 4.5 Ensure the report states the reference set's skew — no m4a files, weighted toward grid-locked material — so agreement is not over-read
- [ ] 4.6 Manually spot-check estimates on hard cases with no ground truth: Konnakol, taiko, layered afro percussion, singing bowls, drones
- [ ] 4.7 Verify `beat_confidence` is low across the STILL folder, which serves as a proxy pulseless set
- [ ] 4.8 If agreement falls below threshold, stop before task group 8 and keep tempo as a search and display feature only

## 5. Key Estimation

- [ ] 5.1 Implement per-window chroma over the shared STFT
- [ ] 5.2 Implement matching against the 24 major and minor key profiles
- [ ] 5.3 Produce `key_sequence` with time positions, `key_confidence`, `mode`, and `modulation_count`
- [ ] 5.4 Decide whether `key_sequence` needs a storage cap or summarized form for very long tracks (design open question)
- [ ] 5.5 Implement Camelot/Open Key derivation from a confidently detected key
- [ ] 5.6 Ensure atonal and percussion-only material reports low `key_confidence` rather than asserting a key
- [ ] 5.7 Compare computed keys against the 959 tag `initialkey` values as a secondary sanity check, noting that these tags have no confidence and are themselves unvalidated
- [ ] 5.8 Unit test on synthetic signals: a pure major triad, a pure minor triad, a chromatic sweep, and noise

## 6. Articulation, Dynamics and Spectral Features

- [ ] 6.1 Implement HPSS and derive `hpss_ratio`
- [ ] 6.2 Implement `attack_sharpness`
- [ ] 6.3 Implement `lufs`, `crest_factor` and `dynamic_range` measured from audio, never consulting `iTunNORM`
- [ ] 6.4 Implement `spectral_centroid`, `rolloff`, `flatness` and `bandwidth`
- [ ] 6.5 Implement `stereo_width`, reporting zero rather than null for mono files, and `low_end_energy`
- [ ] 6.6 Sanity-check `hpss_ratio` and `attack_sharpness` against folder expectations: STACATO percussive, STILL harmonic
- [ ] 6.7 Cross-check computed loudness against `iTunNORM` values on the 808 files that carry them, as an independent validation of the loudness implementation only

## 7. Feature Standardization

- [ ] 7.1 Implement standardization of computed features, using robust scaling where distributions are heavy-tailed
- [ ] 7.2 Fit standardization statistics on the training split only, excluding held-out tracks
- [ ] 7.3 Persist standardization statistics alongside model weights
- [ ] 7.4 Apply persisted statistics at classification time without recomputing from the tracks being classified
- [ ] 7.5 Test: a model trained then reloaded produces identical predictions, confirming statistics round-trip correctly
- [ ] 7.6 Test: standardization statistics computed on a training split differ from those over the full dataset, confirming no held-out leakage

## 8. Incremental Classifier Integration

- [ ] 8.1 Integrate group 1 — tempo candidates, `beat_confidence`, `onset_rate` — and measure overall, format-stratified and duration-stratified held-out accuracy
- [ ] 8.2 Integrate group 2 — `hpss_ratio`, `attack_sharpness` — and measure
- [ ] 8.3 Integrate group 3 — `lufs`, `crest_factor`, `dynamic_range` — and measure
- [ ] 8.4 Integrate group 4 — key, `mode`, `modulation_count` — and measure
- [ ] 8.5 Integrate group 5 — spectral features, `stereo_width` — and measure
- [ ] 8.6 Drop any group from the classifier feature vector that did not improve held-out accuracy, keeping it stored for search and display, and report the outcome per group
- [ ] 8.7 Confirm the leak test still reports accuracy at base rate after every integration
- [ ] 8.8 Watch the train/held-out gap across integrations and add regularization to the linear head if overfitting appears, noting the head currently has none
- [ ] 8.9 Check for redundancy among correlated features (`onset_rate`, `hpss_ratio`, `attack_sharpness`) and drop redundant inputs
- [ ] 8.10 Confirm LYRICAL is excluded from success criteria per the proposal's non-goals

## 9. Search and Display

- [ ] 9.1 Switch `--bpm-min` and `--bpm-max` to filter on computed tempo
- [ ] 9.2 Add `--tempo`, `--camelot`, `--min-dynamics` and `--has-pulse` filters
- [ ] 9.3 Exclude tracks with undefined relevant features from filtered results rather than matching against substituted values
- [ ] 9.4 Display computed and tag-derived values together where both exist, distinguishable by provenance
- [ ] 9.5 Implement grounded match explanations reporting the computed features that contributed to a ranking
- [ ] 9.6 Omit undefined features from explanations rather than reporting substituted values
- [ ] 9.7 Add feature attribution to `classify` output
- [ ] 9.8 Note the user-visible behaviour change: tempo-filtered searches now consider 1011 tracks rather than 186 and will return different results

## 10. Validation on the Real Library

- [ ] 10.1 Run the full analysis pass over all 1011 tracks; confirm complete coverage and zero failures
- [ ] 10.2 Publish the tempo validation report from group 4
- [ ] 10.3 Report final accuracy against the confound-free baseline from 1.2, with all three stratifications
- [ ] 10.4 Re-run the sample search queries and confirm rhythmic and production queries have improved from their previous 0.28–0.52 range
- [ ] 10.5 Verify tempo filtering now returns sensible results across the full library
- [ ] 10.6 Confirm `beat_confidence` separates STILL from the other folders, as the design predicts
- [ ] 10.7 Run the full test suite and confirm all tests pass, including the guards inherited from the prior change

## 11. Housekeeping

- [ ] 11.1 Document the one-time analysis cost and the `analyzer_version` recomputation behaviour
- [ ] 11.2 Confirm no real library paths, embeddings, feature records or tag-derived personal data are committed
- [ ] 11.3 Record which feature groups were retained and which were dropped, with their measured effect, so the decisions are recoverable later
