## 1. Prerequisites

- [x] 1.1 Confirm `eliminate-feature-confounds` is complete and archived; this change's spec deltas are written against the post-archive baseline
- [x] 1.2 Record the confound-free baseline from that change (overall, format-stratified and duration-stratified held-out accuracy) as the reference all measurements here are compared against — see "Reference Baseline" in `design.md`
- [x] 1.3 Confirm the retained reference set is queryable: 186 tag BPM values and 166 Traktor beatgrids
- [x] 1.4 Extract Traktor beatgrid BPM values from the `id3v2_priv.TRAKTOR4` frames into a queryable form for validation use — `src/analysis/traktor.rs` reads the `HBPM` chunk; `tempo_reference` in `src/store.rs` holds it

## 2. Shared Analysis Infrastructure

- [x] 2.1 Expose the STFT from `src/mel.rs` so estimators share one transform rather than recomputing it
- [x] 2.2 Create `src/analysis/` module structure with one submodule per feature family (tempo, key, articulation, dynamics, spectral)
- [x] 2.3 Decide and implement the analysis window: whole-track, streamed end to end — see D12 in `design.md`; the 71-minute track costs 9.2 s and 197 MB, so an excerpt buys nothing
- [x] 2.4 Add the `audio_features` table keyed by `track_id`, with `analyzer_version`
- [x] 2.5 Extend `analyzer_version` gating to cover feature rows: skip current, recompute older, no flag required — `FEATURE_VERSION` in `src/analyzer.rs`, `get_tracks_needing_features` in `src/store.rs`, driven by `src/commands/analyze.rs`
- [x] 2.6 Wire the analysis pass to reuse the decode performed during ingest rather than decoding a second time — resolved as *not applicable*: there is no shared decode to reuse (ingest decodes sampled windows, analysis needs the whole track at another rate), and the second decode is ~2% of ingest's cost. See D13 in `design.md`.
- [x] 2.7 Make the analysis pass resumable and duration-weighted in its progress reporting — `src/commands/analyze.rs`; each track commits on its own, so an interruption loses only the track in flight
- [x] 2.8 Test: every track with decodable audio receives exactly one feature record regardless of which tags its file carried — `test_analysis_covers_every_decodable_track_regardless_of_tags`

## 3. Tempo Estimation

- [x] 3.1 Implement an onset envelope over the shared STFT
- [x] 3.2 Implement a tempogram producing ranked `{bpm, strength}` candidates rather than a single value
- [x] 3.3 Ensure octave relationships are represented explicitly in the candidate list rather than silently resolved
- [x] 3.4 Implement `beat_confidence` such that pulseless material scores low
- [x] 3.5 Implement `tempo_stability` distinguishing grid-locked from drifting material
- [x] 3.6 Implement `onset_rate`
- [x] 3.7 Enforce that pulseless tracks yield an empty candidate list with no default, fallback or cohort-mean tempo anywhere in the record
- [x] 3.8 Unit test on synthetic signals: a click track at known BPM, a half-time variant, silence, and white noise
- [x] 3.9 Test: no constant sentinel value appears in any feature record or feature vector for pulseless tracks — `test_pulseless_tracks_store_no_substituted_tempo`

## 4. Tempo Validation Gate

- [x] 4.1 Implement the validation report: octave-corrected agreement, raw agreement, octave error rate, per-label breakdown — `examples/tempo_validation.rs`; also reports abstentions, a `PULSE_THRESHOLD` sweep, and the hard cases
- [x] 4.2 Choose and document the agreement tolerance, accounting for possible rounding in Traktor-written values (design open question) — ±2% (MIREX convention), which absorbs the ±0.5 BPM rounding in integer tag values; see D14
- [x] 4.3 Document and publish the acceptance threshold for octave-corrected agreement before running the comparison, so the gate is not set after seeing results — D14 was committed before the estimator was ever scored; the thresholds live as constants in `examples/tempo_validation.rs:31`
- [x] 4.4 Run the report against the 186 tag BPMs and 166 Traktor beatgrids — see D15. Octave-corrected agreement 100.0% against the beatgrids (99.3% against tags); abstention 21.7%
- [x] 4.5 Ensure the report states the reference set's skew — no m4a files, weighted toward grid-locked material — so agreement is not over-read — printed in the "Reference set" and "How to read this" sections
- [x] 4.6 Manually spot-check estimates on hard cases with no ground truth: Konnakol, taiko, layered afro percussion, singing bowls, drones — "Hard cases" section of the report. Konnakol 100.0 BPM at 0.57, Djembé 107.7 at 0.61; singing bowls, mantras and plainchant all abstain at 0.05–0.11. One doubtful case in fifteen: `Ethno Hang` abstains at 0.15 against a Traktor grid of 90
- [x] 4.7 Verify `beat_confidence` is low across the STILL folder, which serves as a proxy pulseless set — mean 0.086 on 153 STILL tracks, of which 3 (2.0%) are given a tempo, against STACATO 0.513 / 94.6%. Full table in D15
- [x] 4.8 If agreement falls below threshold, stop before task group 8 and keep tempo as a search and display feature only — **resolved: tempo enters the classifier.** Agreement passed at 100%; the abstention clause failed at 21.7% but was justified by a premise D15 falsified, and it was policing a hole that does not exist on the model side (`beat_confidence` is defined for every track and separates STILL from FLOWING by 2.2× *inside* the abstention region). `PULSE_THRESHOLD` is scoped to display and filtering, unchanged at 0.30. Decided after seeing results, on the user's call — see D18, which records that provenance so the amendment can be discounted appropriately.

## 5. Key Estimation

- [x] 5.1 Implement per-window chroma over the shared STFT — whitened against the bin grid's flat-spectrum response in `src/analysis/frames.rs`
- [x] 5.2 Implement matching against the 24 major and minor key profiles — Temperley's revised profiles, `src/analysis/key.rs`
- [x] 5.3 Produce `key_sequence` with time positions, `key_confidence`, `mode`, and `modulation_count`
- [x] 5.4 Decide whether `key_sequence` needs a storage cap or summarized form for very long tracks — no cap; see D9 in `design.md`
- [x] 5.5 Implement Camelot/Open Key derivation from a confidently detected key — `camelot_of` in `src/analysis/features.rs`, withheld below `KEY_THRESHOLD`
- [x] 5.6 Ensure atonal and percussion-only material reports low `key_confidence` rather than asserting a key — see D10; noise scores 0.01, a chromatic sweep 0.02
- [x] 5.7 Compare computed keys against the 959 tag `initialkey` values as a secondary sanity check, noting that these tags have no confidence and are themselves unvalidated — `cargo run --release --example key_validation -- <db>`. Exact agreement 42.4% against a 4.2% chance rate, rising monotonically with `key_confidence` (21.7% → 38.0% → 53.2%); the tonic matches on 57.4% and the disagreement is mostly mode. See D19, which records the mode bias this exposed.
- [x] 5.8 Unit test on synthetic signals: a pure major triad, a pure minor triad, a chromatic sweep, and noise — cadences rather than bare triads, since a triad alone does not distinguish a tonic from a mediant

## 6. Articulation, Dynamics and Spectral Features

- [x] 6.1 Implement HPSS and derive `hpss_ratio` — median-filtered harmonic/percussive separation in `src/analysis/articulation.rs`
- [x] 6.2 Implement `attack_sharpness` — `src/analysis/articulation.rs`
- [x] 6.3 Implement `lufs`, `crest_factor` and `dynamic_range` measured from audio, never consulting `iTunNORM` — `src/analysis/dynamics.rs`, ITU-R BS.1770 K-weighting
- [x] 6.4 Implement `spectral_centroid`, `rolloff`, `flatness` and `bandwidth` — `src/analysis/spectral.rs`
- [x] 6.5 Implement `stereo_width`, reporting zero rather than null for mono files, and `low_end_energy` — `src/analysis/stereo.rs`
- [x] 6.6 Sanity-check `hpss_ratio` and `attack_sharpness` against folder expectations: STACATO percussive, STILL harmonic — confirmed over 1011 tracks. `hpss_ratio` STILL 0.883 > LYRICAL 0.799 > FLOWING 0.757 > STACATO 0.663; `attack_sharpness` STACATO 59.0 > FLOWING 43.0 > LYRICAL 35.6 > STILL 26.6. Both orderings are monotone in the expected direction.
- [x] 6.7 Cross-check computed loudness against `iTunNORM` values on the 808 files that carry them, as an independent validation of the loudness implementation only — `cargo run --release --example loudness_itunnorm`: exactly 808 tagged files, Pearson r = 0.827, median offset +0.30 dB, median absolute deviation 1.31 dB. Sound Check is not a BS.1770 measurement, so an offset and a degree of scatter are expected; the correlation is what validates the implementation.
- [x] 6.8 Probe candidate stillness features before adding any, so only measured winners enter the schema — `examples/stillness_probe.rs` scored 14 candidates against 5 incumbents over 293 pulseless labelled tracks. See D16: two survivors, and `swell_rate` (AUC 0.502), every drift measure, and `diffuseness` (r = 0.98 with `stereo_width`) all rejected.
- [x] 6.9 Implement `decay_time` — median time for energy to fall 10 dB after an onset, cut off at the next onset, abstaining below 5 usable events — `src/analysis/articulation.rs:256`
- [x] 6.10 Implement `timbre_jitter` — mean absolute frame-to-frame change in log2 spectral centroid over audible frames only — `src/analysis/spectral.rs:80`
- [x] 6.11 Bump `FEATURE_VERSION` and re-run the pass so every row carries the new columns — version 2; 1011 succeeded, 0 failed, 129 s wall
- [x] 6.12 Confirm the stored columns reproduce the probe and separate the labels — they match to three decimals on the probed subset, and over the whole library both order all four labels monotonically: `decay_time` STILL 0.753 > LYRICAL 0.287 > FLOWING 0.200 > STACATO 0.130, `timbre_jitter` in the reverse order. See D17.
- [x] 6.13 Unit test `decay_time` and `timbre_jitter` on synthetic signals, including the cases where each must abstain — `a_long_tail_measures_longer_than_a_short_one`, `a_tail_is_cut_off_at_the_next_event`, `too_few_events_yields_no_decay_time_rather_than_a_guess`, `a_steady_tone_jitters_less_than_a_changing_one`, `a_silent_tail_is_not_counted_as_timbral_movement`

## 7. Feature Standardization

- [x] 7.1 Implement standardization of computed features, using robust scaling where distributions are heavy-tailed — `src/featurization.rs`
- [x] 7.2 Fit standardization statistics on the training split only, excluding held-out tracks — `FeatureStandardizer::fit` is called on the training split in `src/eval.rs`
- [x] 7.3 Persist standardization statistics alongside model weights — `feature_stats` column on `models`, written in `src/commands/train.rs`
- [x] 7.4 Apply persisted statistics at classification time without recomputing from the tracks being classified — `src/commands/classify.rs`
- [x] 7.5 Test: a model trained then reloaded produces identical predictions, confirming statistics round-trip correctly — `statistics_round_trip_through_json`
- [x] 7.6 Test: standardization statistics computed on a training split differ from those over the full dataset, confirming no held-out leakage — `statistics_fit_on_a_split_differ_from_statistics_fit_on_everything`
- [x] 7.7 Implement octave folding of the primary tempo into [70, 140) at feature-vector construction time, leaving the stored candidate list unresolved — 95 of 632 tempos read at 140 BPM or above and are double-time readings; unfolded they land in the wrong basis bin. See D18 — `fold_tempo` in `src/featurization.rs`
- [x] 7.8 Encode folded tempo as 7 overlapping Gaussian basis functions over log-tempo rather than as one standardized scalar, so a non-monotonic relation is learnable and a pulseless track reads as all-bases-zero rather than as a substituted mean — see D18 — `tempo_bands` in `src/featurization.rs`
- [x] 7.9 Test: a pulseless track's tempo bases are all zero, and no tempo basis is ever filled from a cohort mean or a tag BPM — `a_pulseless_track_activates_no_tempo_band`
- [x] 7.10 Test: a track whose primary tempo is double another's produces the same basis activation after folding — `a_double_time_reading_encodes_like_its_half`

## 8. Incremental Classifier Integration

- [x] 8.1 Integrate group 1 — tempo candidates, `beat_confidence`, `onset_rate` — and measure overall, format-stratified and duration-stratified held-out accuracy. Tempo enters as folded log-tempo bases per 7.7–7.8, not as a scalar: D18 shows the relation is a bump (120–130 BPM is 70.3% STACATO, the bands either side 38.9% and 12.1%), so a scalar encoding would report no improvement and cause 8.6 to drop a feature that carries the strongest signal in the library.
- [x] 8.2 Integrate group 2 — `hpss_ratio`, `attack_sharpness` — and measure
- [x] 8.3 Integrate group 3 — `lufs`, `crest_factor`, `dynamic_range` — and measure
- [x] 8.4 Integrate group 4 — key, `mode`, `modulation_count` — and measure
- [x] 8.5 Integrate group 5 — spectral features, `stereo_width` — and measure
- [x] 8.6 Drop any group from the classifier feature vector that did not improve held-out accuracy, keeping it stored for search and display, and report the outcome per group
- [x] 8.7 Confirm the leak test still reports accuracy at base rate after every integration
- [x] 8.8 Watch the train/held-out gap across integrations and add regularization to the linear head if overfitting appears, noting the head currently has none
- [x] 8.9 Check for redundancy among correlated features (`onset_rate`, `hpss_ratio`, `attack_sharpness`) and drop redundant inputs
- [x] 8.10 Confirm LYRICAL is excluded from success criteria per the proposal's non-goals
- [x] 8.11 Integrate the stillness pair — `decay_time`, `timbre_jitter` — as its own group and measure, so D16's estimate of +0.019 AUC is tested against held-out accuracy rather than assumed. `decay_time` is `None` on 1.9% of tracks, so the head must handle its absence without substituting a value.

## 9. Search and Display

- [x] 9.1 Switch `--bpm-min` and `--bpm-max` to filter on computed tempo, withholding a tempo below `PULSE_THRESHOLD` — the threshold's only remaining job, per D18
- [x] 9.2 Add `--tempo`, `--camelot`, `--min-dynamics` and `--has-pulse` filters
- [x] 9.3 Exclude tracks with undefined relevant features from filtered results rather than matching against substituted values
- [x] 9.4 Display computed and tag-derived values together where both exist, distinguishable by provenance
- [x] 9.5 Implement grounded match explanations reporting the computed features that contributed to a ranking
- [x] 9.6 Omit undefined features from explanations rather than reporting substituted values
- [x] 9.7 Add feature attribution to `classify` output — `--explain` reports `weight × value` per feature for the linear head, with undefined computed features contributing zero
- [x] 9.8 Note the user-visible behaviour change: tempo-filtered searches now consider 1011 tracks rather than 186 and will return different results

## 10. Validation on the Real Library

- [x] 10.1 Run the full analysis pass over all 1011 tracks; confirm complete coverage and zero failures — 1011 succeeded, 0 failed, 162 s wall at 10 workers
- [x] 10.2 Publish the tempo validation report from group 4 — reproducible via `cargo run --release --example tempo_validation -- <db>`, with the figures recorded in D15 of `design.md`
- [x] 10.3 Report final accuracy against the confound-free baseline from 1.2, with all three stratifications — D21 in `design.md`: held-out 80.8% vs 80.2% baseline; duration gap 16.9→4.4 pp, format gap 11.2→14.7 pp (noise on n=29 mp3)
- [x] 10.4 Re-run the sample search queries and confirm rhythmic and production queries have improved from their previous 0.28–0.52 range — D21 records the four queries (`--has-pulse false`, `--tempo 120-135`, `--camelot 8A`, `--min-dynamics 8`) and the improvement is the filter surface/coverage, not the embedding score
- [x] 10.5 Verify tempo filtering now returns sensible results across the full library — D21: bands return only in-band computed tempos, pulse filters only estimator-tempos, Camelot only the requested wheel position
- [x] 10.6 Confirm `beat_confidence` separates STILL from the other folders, as the design predicts — mean 0.086 (STILL) vs 0.263 (LYRICAL), 0.386 (FLOWING), 0.513 (STACATO); 2.0% of STILL is given a tempo against 94.6% of STACATO
- [x] 10.7 Run the full test suite and confirm all tests pass, including the guards inherited from the prior change — 138 lib + 138 bin + 43 integration, 2 ignored, zero failures

## 11. Housekeeping

- [x] 11.1 Document the one-time analysis cost and the `analyzer_version` recomputation behaviour — Housekeeping section of `design.md`
- [x] 11.2 Confirm no real library paths, embeddings, feature records or tag-derived personal data are committed — Housekeeping section of `design.md`
- [x] 11.3 Record which feature groups were retained and which were dropped, with their measured effect, so the decisions are recoverable later — D20 + Housekeeping section of `design.md`
