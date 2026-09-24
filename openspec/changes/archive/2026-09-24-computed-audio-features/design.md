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

## Reference Baseline

Measured 2026-09-24 via `cargo run --release --example baseline_confounds`, on
917 labeled tracks, 735 train / 182 held out from the stored `holdout` table.
Every accuracy figure in this change is reported against **B. audio-only**,
which is the feature set as `eliminate-feature-confounds` left it.

| Feature set | dim | in-sample | held-out overall | format gap | duration gap |
|---|---|---|---|---|---|
| A. confounded (embedding + BPM + key) | 537 | 92.8% | 78.0% | 13.8 pp | 16.4 pp |
| **B. audio-only (embedding) — the baseline** | 512 | 91.4% | **80.2%** | **11.2 pp** | **16.9 pp** |

Majority-label floor: 60.4%.

Stratified detail for the baseline: m4a 78.4% (n=153), mp3 89.7% (n=29);
200–400 s 74.7% (n=95), 400–600 s 85.5% (n=69), 600–900 s 91.7% (n=12),
&gt;900 s 75.0% (n=4), &lt;200 s 100% (n=2). Strata with n below 10 are too small
to read; the duration gap is quoted over n≥10 buckets only.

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

### D9: `key_sequence` is stored whole, uncapped

Resolves the open question about a storage cap.

The sequence is stored as merged segments held to a 20-second minimum, not as per-window values, so its length is bounded by the track's duration rather than by the analysis resolution: the longest track in the library (71 minutes) cannot exceed 213 segments, and each segment serializes to about 80 bytes of JSON. The worst case is therefore ~17 kB and the typical case is one segment. That is small enough that a cap or a summarized form would add a lossy special case to save nothing worth saving.

The bound depends on the merge keeping short excursions out of the sequence, which is the same mechanism that stops a passing chord being reported as a modulation — so a regression that inflated the sequence would show up as a wrong `modulation_count` first.

### D10: Key confidence is correlation scaled by how far the chroma is from flat

Profile correlation on its own cannot express "no key". It is offset- and scale-free, so an almost perfectly flat chroma still has a shape, and the best of 24 rotations fits that shape by chance: measured on this implementation, white noise correlates at 0.67 and a chromatic sweep at 0.52, both above any threshold a real key would have to clear.

Confidence is therefore the correlation multiplied by the chroma's relative spread (standard deviation over mean), saturating at the spread of a key profile itself. Noise and sweeps have a relative spread of 0.01–0.05 against ~1.0 for a cadence, which separates them by two orders of magnitude while leaving a genuinely tonal track's confidence essentially equal to its correlation.

This works only because the chroma is whitened first — divided by the response a flat spectrum would produce — since the bin grid's own geometry otherwise gives noise a lumpy chroma with a relative spread large enough to survive the scaling.

### D11: One resampler drives both the whole-clip and the streaming path

The analysis pass cannot hold a track at its source rate — 71 minutes at 44.1 kHz is 750 MB of `f32` before conversion starts — so it streams. Streaming a packet at a time through a *fresh* resampler is not an option: each one starts against silence, so every packet boundary stamps a filter transient into the output and the onset detector reads those as hits. `StreamResampler` therefore keeps one resampler alive for the whole track and compensates its reported delay once, at the head.

`resample`, the whole-clip helper the embedding path uses, is now implemented on top of that same stream rather than rubato's `process_all`. This is not tidiness. `process_all_into_buffer` compacts the filter delay out of its output by copying `output_delay` frames rather than the whole block it had produced, so the frames between the delay and the end of the first chunk keep stale audio — measured here as 640 corrupted frames (13 ms) at the head of every converted clip, at 44.1→48 kHz. Chunk placement starts at 5% of a track, so no embedding ever saw it, but the analysis stream reads from frame zero and would have. Driving the stream ourselves avoids the path entirely and makes the two callers byte-identical by construction, which is what lets a feature and an embedding be said to describe the same audio.

The cost is that `resample` now returns `output_delay` fewer frames than `ratio × input`, because the head it drops is real. That is the price of output frame `n` corresponding to the input instant it came from, which every feature timestamp depends on.

### D12: The pass covers the whole track, because an excerpt would cost more than it saves

Resolves the open question about whole-track versus a long contiguous excerpt.

The pass streams the file end to end. Two of the five feature groups are
defined over the whole track and not over a sample of it: a tempogram taken
over 40 seconds of a ten-minute track is an estimate of that 40 seconds, and
`modulation_count` is not defined at all without continuity.

The open question assumed whole-track coverage would cost materially more on
the 71-minute file. Measured, it does not: that track (`4294 s`, the longest in
the library) analyses in **9.2 s wall, 8.6 s CPU, 197 MB peak RSS** on one
worker — 465× realtime. The whole library, 1011 tracks and 113.3 hours, takes
**162 s wall / 19 min CPU at 10 workers, 704 MB peak RSS**. Against an ingest
that runs CLAP over every chunk, the analysis pass is close to free, so paying
for an excerpt in correctness would buy nothing worth having.

Memory is bounded by the reduced per-frame series rather than by the audio:
audio is converted and reduced a packet at a time and never held whole, which
is what makes the longest track cost 197 MB instead of the 750 MB its decoded
samples alone would occupy.

### D13: The analysis pass is its own command, and decodes the file itself

Revises the "reuse the decode performed during ingest" line above, which was
written before the two paths' shapes were known.

There is no decode to reuse. Ingest decodes 4–16 sampled ten-second windows,
because that is all CLAP sees; the analysis pass needs the track end to end at
a different sample rate (D12, and the asymmetry noted in D1). The only way to
make it one decode would be to invert ingest — stream the whole file once and
carve the embedding chunks out of that stream — which would change the samples
a chunk is built from, bump `ANALYZER_VERSION`, and force a full re-embed of
the library through CLAP. That is a very large bill for an optimisation whose
whole prize is measured below.

The prize is small. The analysis pass costs 162 s over the entire library
against an ingest measured in hours, so the second decode is roughly 2% of the
work and disappears into page cache when the two are run back to back. Keeping
`analyze` a separate command also keeps the rollback story in the migration
plan intact: feature rows can be dropped without touching a single embedding.

`specs/audio-analysis/spec.md` requires reuse "where the two run together";
they do not run together, so the requirement is satisfied vacuously rather than
quietly dropped.

### D14: The tempo gate, fixed before the comparison is run

Written and committed **before** the estimator was scored against the
reference set, so the gate cannot be moved to fit the result. Task 4.3 exists
for exactly this reason.

**Tolerance (4.2).** An estimate agrees with a reference when it is within
**±2%** of it. Two percent is the conventional MIREX tolerance, and it also
absorbs the rounding in this library's tag values: `tracks.bpm` is stored as an
integer, so a tag can be up to 0.5 BPM from the tempo it describes, and 2% of a
typical 120 BPM track is 2.4 BPM — comfortably wider. Traktor's beatgrid values
are full floats and get the same 2%, which is therefore the stricter test of
the two.

**Octave correction.** An estimate is octave-corrected-correct when the
estimate, or the estimate scaled by any of ×2, ÷2, ×3, ÷3, agrees within the
tolerance. The triplet ratios are included because this library has 6/8 and
polyrhythmic material where three-against-two is a real metrical reading rather
than an estimator slip. Raw agreement (no scaling) and the octave error rate
(agreement only after ×2 or ÷2) are reported alongside, never folded together.

**Acceptance threshold.** The gate passes when **both** hold against the
Traktor beatgrids, which are the unrounded and therefore stronger reference:

1. octave-corrected agreement **≥ 80%** of the reference tracks the estimator
   reported a tempo for, and
2. the estimator abstained on **≤ 15%** of the reference set.

The second condition exists because the first can be bought by abstaining:
answering only the easy tracks would give a fine agreement figure and a useless
estimator. The reference set is grid-locked club material, so an abstention
there is itself a failure, which is not true of the library at large.

Tag BPM figures are reported next to these but do not set the gate: they are
rounded, and 186 of them overlap heavily with the beatgrid set.

**If the gate fails**, task 4.8 applies: tempo stays a search and display
feature and group 8 does not begin. The features remain stored either way —
storage and model input are separate decisions (D8).

### D15: The gate outcome — agreement passed, abstention failed

Run with `cargo run --release --example tempo_validation -- <db>` over all 1011
analysed tracks. Reference set: 187 tracks carry a reference tempo — 186 integer
tag BPMs, 166 Traktor beatgrids, 165 both. Composition: mp3 176, aiff 11, no m4a
at all; FLOWING 107, STACATO 40, STILL 15, LYRICAL 1.

| Reference | n | abstain | raw | oct-corrected | oct-error | any candidate |
| --- | --- | --- | --- | --- | --- | --- |
| Tag BPM (rounded) | 186 | 19.4% | 77.3% | 99.3% | 22.0% | 99.3% |
| Traktor beatgrid | 166 | 21.7% | 74.6% | **100.0%** | 25.4% | 100.0% |

Against the two conditions of D14:

1. octave-corrected agreement **100.0%** vs a ≥ 80% threshold — **pass**, and by
   a wide margin. Of the 130 gridded tracks the estimator answered, not one is
   outside tolerance under any permitted ratio. Raw agreement is 74.6%, so the
   remaining quarter are metrical readings of the same pulse rather than wrong
   tempos: 25.4% are ×2 or ÷2, and STACATO — where the grid is least ambiguous —
   agrees raw on 100% of 36 answered tracks.
2. abstention **21.7%** vs a ≤ 15% limit — **fail**. 36 of 166.

So the gate fails as written, on abstention alone.

**Why the second condition did not measure what it was written to measure.** Its
justification in D14 was that "the reference set is grid-locked club material,
so an abstention there is itself a failure". The report shows that premise is
false: 14 of the 36 abstentions are STILL tracks, and most of the other 21 are
ambient FLOWING material — `Shavasana`, `Sema Yaka (Ambient Mix)`, `Ethno Hang`.
Traktor grids whatever is loaded into it, drone included, so carrying a beatgrid
is evidence that a DJ once opened the file, not that the file has a pulse. On the
one cohort where the premise does hold, STACATO, abstention is 2.7% — one track
in 37.

**What passing would have cost.** `beat_confidence` is stored for every track, so
the effect of a lower `PULSE_THRESHOLD` can be read off directly:

| Threshold | Reference abstention | STILL given a tempo |
| --- | --- | --- |
| 0.10 | 6.6% | 35 of 153 (22.9%) |
| 0.15 | 10.8% | 20 of 153 (13.1%) |
| 0.20 | 13.9% | 14 of 153 (9.2%) |
| 0.25 | 16.3% | 8 of 153 (5.2%) |
| **0.30 (shipped)** | **21.7%** | **3 of 153 (2.0%)** |

Meeting the 15% limit needs a threshold near 0.20, which quadruples the share of
the pulseless folder handed a tempo. That is the trade the gate was supposed to
protect against, in the opposite direction, and the threshold has been left
where it was. Note also that agreement cannot be re-scored at these thresholds
without re-analysing: below the threshold the candidate list is emptied on
purpose (D3, task 3.7), so an abstaining record holds no tempo to check.

**Pulselessness (4.7).** Over the whole library rather than the reference subset:

| Label | n | mean `beat_confidence` | max | given a tempo |
| --- | --- | --- | --- | --- |
| STACATO | 130 | 0.513 | 0.764 | 94.6% |
| FLOWING | 553 | 0.386 | 0.781 | 74.1% |
| LYRICAL | 81 | 0.263 | 0.529 | 34.6% |
| STILL | 153 | 0.086 | 0.488 | 2.0% |

**Hard cases (4.6).** No ground truth exists for any of these, so the check is
inspection only. Konnakol — syllabic vocal percussion, genuinely pulsed — gets
100.0 BPM at 0.57. Djembé 107.7 at 0.61, Afro Cello 159.8 at 0.44. Singing
bowls, Bija Mantras, Wind Mantras and Plainchant all abstain, at 0.05–0.11. The
one doubtful entry is `Tikki Masala - Ethno Hang`, which abstains at 0.15 against
a Traktor grid of 90: hang drum is struck, so a pulse is plausibly there and was
missed. One doubtful case in fifteen.

**Resolution of 4.8 is deferred to the user**, because the two readings point
opposite ways and neither is a matter of fact: the gate failed as committed, and
the condition it failed was justified by a premise the data contradicts.
Re-deriving the threshold now is precisely what 4.3 exists to forbid.

### D16: The stillness probe — fourteen candidates, two survivors

Pulselessness identifies candidates for STILL and then goes quiet: of the 353
tracks the estimator declines to give a tempo, the manual labels split 150 STILL
/ 143 FLOWING / 53 LYRICAL / 7 STACATO. Since every stored feature is an
energy-weighted *mean* over the frame series, all of a track's movement is
computed during the pass and discarded at the last step. This probe asks whether
keeping the movement separates the two.

Run with `cargo run --release --example stillness_probe -- <db>`; 33 seconds over
293 tracks. Scored by AUC — the chance a random STILL track reads higher than a
random FLOWING one — on pulseless tracks only, because that is the subset the
question is about. **The 21 pulseless FLOWING tracks carrying a human-written
tempo were held out of the scoring**, one of which is named
`05 Need It [grid not accurate].m4a`: those are beats the estimator missed, and
scoring against them would credit a stillness feature for fixing a detection bug.

| Candidate | STILL | FLOWING | \|AUC−.5\| | Verdict |
|---|---|---|---|---|
| `flux_mean` | 32.9 | 64.6 | **.377** | **fix and retest** — r = 0.63 with `lufs` |
| `timbre_jitter` | 0.075 | 0.135 | **.368** | **promote** |
| `chroma_jitter` | 0.034 | 0.053 | .322 | redundant (r = 0.66 with `timbre_jitter`) |
| `decay_time` | 0.77 s | 0.28 s | **.310** | **promote** |
| `loud_jitter` | 0.647 | 0.866 | .248 | redundant (r = 0.72) |
| `diffuseness` | 0.493 | 0.308 | .222 | reject — **r = 0.98 with `stereo_width`** |
| `hf_decorrelation` | 0.578 | 0.430 | .158 | reject, same reason |
| `ioi_cv` | 1.45 | 1.29 | .115 | reject |
| `swell_period` | 3.78 s | 3.73 s | .108 | reject |
| `chroma_drift` | 0.193 | 0.202 | .046 | reject |
| `loud_drift` | 6.82 | 6.40 | .045 | reject |
| `active_ratio` | 0.992 | 0.991 | .031 | reject |
| `timbre_drift` | 0.474 | 0.483 | .015 | reject |
| `swell_strength` | 0.801 | 0.805 | **.002** | reject — at chance |

**Two design hypotheses died here, and both were mine.**

*The two-timescale idea was half right and half worthless.* The prediction was
that short-term jitter would be similar for a drone and a swelling pad while
long-term drift would separate them. The short half is the strongest thing in
the table; the long half is the weakest. Every drift measure —
`loud_drift` .045, `chroma_drift` .046, `timbre_drift` .015 — is indistinguishable
from noise. Over three-second windows, still music and flowing music develop by
the same amount; they differ in what happens *between adjacent frames*.

*`swell_rate` is dead.* It was proposed as "tempo for non-beat-driven music" and
it scores AUC 0.502, the single most useless measurement in the probe. Both
groups return a strength near 0.80, which says the normalization is saturating
rather than discriminating. Ambient music in this library drifts; it does not
cycle, so there is no period for a comb filter to find.

**`decay_time` is the real find.** Median time for energy to fall 10 dB after an
onset: 0.77 s on STILL against 0.28 s on FLOWING, nearly three times the tail. It
is also the most independent of the strong measures — its largest correlation
with anything already stored is 0.48 — so it is close to pure new information
rather than a restatement of `hpss_ratio`.

**`diffuseness` was the biggest miss.** It was argued as a distinct spatial axis;
it correlates with the existing `stereo_width` at **r = 0.98**. It is that
feature under another name and earns nothing.

**Validity check.** Every surviving candidate places the held-out missed-beat
group with FLOWING rather than STILL — `decay_time` 0.24 s against FLOWING's
0.28 s and STILL's 0.77 s — so none of them is merely tracking the tempo
estimator's blind spot.

**Do they stack?** Each set standardized, sign-oriented and averaged — no fit, so
no split to leak:

| Feature set | n | AUC |
|---|---|---|
| `hpss_ratio` | 272 | 0.815 |
| `hpss_ratio + beat_confidence + onset_rate` | 272 | 0.885 |
| `hpss_ratio + beat_confidence + onset_rate + lufs` | 272 | **0.919** |
| `decay_time` | 261 | 0.810 |
| `decay_time + timbre_jitter` | 261 | 0.868 |
| `... + decay_time` | 261 | 0.896 |
| `... + decay_time + timbre_jitter` | 261 | 0.904 |

Two conclusions, and the second is uncomfortable. The new pair buys **+0.019 AUC**
over the trustworthy incumbents — real but modest, and it corrects the earlier
claim that the stored features separate these groups "only weakly": jointly they
reach 0.885, and no single feature was ever the right thing to look at.

And `lufs` alone buys **+0.034**, nearly twice as much as both new features
together — while being the least trustworthy number in the table. STILL is
mastered 3.8 dB quieter than FLOWING, which is a fact about the releases rather
than about the music, and exactly the kind of correlate `eliminate-feature-confounds`
existed to strip out. It should not be promoted on the strength of this result.
Flagged for group 8 to watch: if `lufs` carries a large weight, the model is
partly a loudness-war detector.

**`flux_mean` is not promotable as measured.** It tops the table, and it
correlates with `lufs` at 0.63 because the flux series is unnormalized and so
scales with level. Energy-normalize it and re-probe before believing it.

### D17: `decay_time` and `timbre_jitter` promoted; what the stored columns show

**Decision.** The two survivors of D16 are now computed by the pass and stored.
`FEATURE_VERSION` moves from 1 to 2, so every existing feature row is stale and
is recomputed without a flag. Nothing else from the probe is promoted.

Where they live, and why there rather than in a module of their own:

- `decay_time` joins the articulation stage (`src/analysis/articulation.rs:256`).
  It is the mirror of `attack_sharpness` — the same onsets, read forwards instead
  of backwards — and it reuses that stage's onsets for the same reason: so the
  attack and the decay cannot end up describing different events.
- `timbre_jitter` joins the spectral stage (`src/analysis/spectral.rs:80`), which
  is otherwise entirely energy-weighted means. The module header now says so
  plainly: every other field there averages movement away, and this one measures
  only the movement.

Two implementation choices are worth recording because they are where a sentinel
would otherwise have crept back in.

**`decay_time` abstains rather than reporting the gap.** A decay is cut off at
the next onset, and if the energy has not fallen 10 dB by then the event is not
counted at all. Below `MIN_DECAYS` = 5 usable events the feature returns `None`.
The tempting alternative — record the window length when the tail never
completes — would credit every dense track with a tail equal to its beat
spacing, which is a number about the arrangement masquerading as a number about
the room. `a_tail_is_cut_off_at_the_next_event` pins this: a 600 ms tail struck
every 500 ms yields `None`, not 0.5.

**`timbre_jitter` drops silent frames rather than bridging them.** The centroid
of near-silence is the centroid of the noise floor and wanders freely; a fade-out
or a gap between movements would otherwise be reported as timbral movement in the
music. Frames below −60 dB relative to the track's 95th-percentile frame are
excluded, and the step across a gap is measured between the frames either side of
it — a pause read as continuity, which is how it sounds.

**The stored columns reproduce the probe, and go further than it did.** Re-running
the pass over all 1011 tracks at version 2: 1011 succeeded, 0 failed, 129 s wall
at 10 workers, 1.05 GB peak RSS (up from 704 MB, the cost of holding the onset
list alongside the series). On the pulseless subset the probe was run over, the
stored values match it to three decimals — `decay_time` 0.766 s on STILL against
0.275 s on FLOWING, `timbre_jitter` 0.0747 against 0.1352.

Over the **whole** library, which the probe never tested, both features order all
four labels monotonically:

| Label | n | `decay_time` (s) | `timbre_jitter` (oct/frame) |
|---|---|---|---|
| STILL | 153 | **0.753** | **0.076** |
| LYRICAL | 81 | 0.287 | 0.148 |
| FLOWING | 553 | 0.200 | 0.210 |
| STACATO | 130 | **0.130** | **0.248** |

That is a stronger result than D16 established. The probe only asked whether the
two features separate STILL from pulseless FLOWING; the stored columns separate
the full four-way ordering in both directions, and `decay_time` spans a factor of
5.8 from end to end.

**Abstention is 1.9% and is not concentrated where expected.** 19 of 1011 tracks
have no `decay_time`. Their mean `onset_rate` is 3.0 against 3.43 for the rest —
so these are not the sparse drones the abstention clause was written for. They are
tracks dense enough that no tail ever completes between events, which is the
dense-material case above behaving as designed rather than a coverage gap.

**Still open from D16, deliberately not acted on here.** `lufs` outperforms both
promoted features on this split (+0.034 against +0.019) while being the least
trustworthy number available, and `flux_mean` tops the probe only because it
scales with level. Neither is promoted. Group 8 should watch `lufs`'s weight for
the reason given above.

### D18: The gate resolved — tempo enters the classifier, the threshold governs display

**Status.** This decision was taken **after** D15's figures were known, on the
user's call, and it changes what D14 committed to. A later reader should weigh it
accordingly: an amendment made in sight of the result is worth less than one made
before it, which is the entire reason task 4.3 exists. What follows is the
reasoning, so that discount can be applied knowingly rather than guessed at.

**Decision.** Computed tempo is a classifier input. `PULSE_THRESHOLD` governs
display and filtering only — a BPM we do not believe is not shown and not
returned by `--bpm-min` — and does not gate model input. `beat_confidence`,
which is defined for every track, is what the model reads.

**Why the abstention clause did not measure what it was aimed at.** D14 set the
15% limit to stop the agreement figure being bought by abstaining, on the premise
that "the reference set is grid-locked club material, so an abstention there is
itself a failure". D15 falsified the premise: 14 of the 36 abstentions are STILL
tracks and most of the rest are ambient FLOWING. Traktor grids whatever is loaded
into it, drone included. On the one cohort where the premise holds — STACATO —
abstention is 2.7%, one track in 37.

**Why the limit was policing a hole that does not exist on the model side.** The
clause assumed a missing tempo means a missing model input. It does not:
`beat_confidence` is continuous and always defined, and it stays informative
*inside* the abstention region. Among the 353 tracks with no reported tempo:

| Label (pulseless only) | n | mean `beat_confidence` |
|---|---|---|
| STACATO | 7 | 0.242 |
| LYRICAL | 53 | 0.191 |
| FLOWING | 143 | 0.179 |
| STILL | 150 | **0.081** |

A 2.2× separation below the cutoff. The model never sees a gap, so the 21.7%
abstention figure has no bearing on group 8.

**And buying the limit would cost the failure mode this change exists to prevent.**
Lowering `PULSE_THRESHOLD` to 0.20 brings reference abstention to 13.9% and passes
the gate — while raising the number of STILL tracks handed a tempo from 3 to 14, a
4.6× increase in fabricated pulses on drone. The threshold is unchanged at 0.30.

**The obvious encoding of tempo would have failed, and looked like tempo does not
matter.** Its relation to the labels is a bump, not a slope. Folding octave
errors into [70, 140) first (see below for why that is necessary):

| Folded tempo | n | STACATO | % STACATO |
|---|---|---|---|
| no pulse | 353 | 7 | 2.0% |
| 70–80 | 75 | 1 | 1.3% |
| 80–90 | 74 | 1 | 1.4% |
| 90–100 | 124 | 4 | 3.2% |
| 100–110 | 93 | 14 | 15.1% |
| 110–120 | 54 | 21 | 38.9% |
| **120–130** | **111** | **78** | **70.3%** |
| 130–140 | 33 | 4 | 12.1% |

60% of every STACATO track in the library sits in one 10 BPM band, and that band
is 70% pure — the strongest single signal measured anywhere in this change. But
the sequence runs 1.3% → 70.3% → 12.1%, so a linear head fed one standardized
log-tempo scalar would find close to nothing, 8.1 would report no improvement,
and 8.6 would dutifully drop tempo. We would have concluded the opposite of the
truth from a correctly-run experiment.

**So tempo is encoded as overlapping basis functions, not as a scalar.** Six to
eight Gaussian bumps over log-tempo, so the head can learn "120–130 means
STACATO" directly. This has a second property that matters more than the first: a
pulseless track gets **all bases zero**, which means "no evidence in any tempo
band" rather than a substituted mean. D3 and task 3.7 are satisfied with no
sentinel and no indicator column.

**Octave folding is a prerequisite, not a refinement.** Of the 632 tracks given a
tempo, 95 read at 140 BPM or above and 3 below 70. Spot-checking every track we
called ≥145 against its reference, 11 of 12 are *exactly* twice it:

```
ours 184.6  tag 92   Telisi.mp3
ours 176.2  tag 88   Luzmila Carpio - Wawakunak Kusiynin
ours 159.8  tag 80   Empowerment.mp3
```

Validation was blind to this by construction — octave-corrected agreement is
100% — but classification is not: an 80 BPM track read as 160 lands in the wrong
basis bin and actively degrades the band structure above. Note also that the
naive [80, 160) fold leaves 159.8 untouched; [70, 140) is what produced the clean
table.

**What this does not change.** The candidate list stays unresolved in storage
(D2): folding happens when the feature vector is built, not when the record is
written, so the metrical ambiguity remains inspectable. Agreement cannot be
re-scored at a lower `PULSE_THRESHOLD` without re-analysing, because candidates
below the threshold are cleared on purpose per task 3.7.

### D19: The key sanity check — ten times chance on tonic, and a mode bias

Task 5.7, run with `cargo run --release --example key_validation -- <db>` over
the 959 tracks carrying an `initialkey` tag (m4a 772, mp3 176, aiff 11 — a
far broader set than the tempo reference, which had no m4a at all). Not a gate:
these tags carry no confidence and were never validated, and some fraction of
them were written by the same class of estimator being tested.

| Set | n | abstain | exact | relative | fifth | any of the three |
| --- | --- | --- | --- | --- | --- | --- |
| all tagged | 959 | 2.7% | 42.4% | 10.8% | 16.4% | 69.7% |
| `key_confidence ≥ 0.50` | 869 | 0.6% | 44.1% | 11.0% | 16.3% | 71.4% |
| chance over 24 keys | | | 4.2% | 4.2% | 16.7% | 25.0% |

Exact agreement is **10× chance**, and agreement tracks the estimator's own
confidence — 21.7% exact in the 0.30–0.50 band, 38.0% in 0.50–0.70, 53.2% above
0.70. That monotonicity is the more informative half of the result: it says
`key_confidence` is measuring something, which is what D10 claimed and what the
synthetic tests in 5.6 could only show at the extremes.

**The tonic is right far more often than the key is.** Taking the interval
between our tonic and the tag's, 57.4% are the same pitch class and a further
18.8% are a perfect fifth away. So three quarters of our answers sit on or next
to the tagged tonic, and the disagreement is mostly about *mode*: mode agreement
is 61.3%, and 10.4% of answers are a minor third above the tag, which is the
relative-major reading of a minor key.

**There is a systematic mode bias, and it is ours.** The tags are 80.1% minor;
we call 46.3% minor. Temperley's profiles applied to a whole-track chroma have
no cadential or bass information to distinguish a minor key from its relative
major — they share all seven notes — so the winner is decided by which tonic
accumulates more weight, and sustained electronic material with a prominent
third will read as the major. That is the expected failure of a profile-matching
estimator and not a defect in this implementation, but it does mean the `mode`
field is the weakest thing in the key group. Group 8.4 measures key, `mode` and
`modulation_count` together; if that group carries, it is worth re-running it
without `mode` to see whether the bias is costing anything.

Note the `fifth` column sits *at* chance (16.4% against 16.7%), which is the
honest reading of it: a fifth-apart agreement is not evidence of anything, and
only the exact and relative columns should be read as signal.

### D20: The group-8 verdict — tempo retained, the other five dropped

Run with `cargo run --release --example feature_integration -- --db <db>`, the
integration ladder trains a linear head on embedding + each incremental feature
prefix, averaged over 10 split seeds, at 2000 epochs / lr 0.01 / weight decay
0.01. The weight decay is the answer to task 8.8: the head had none, and without
it the train/held-out gap widened monotonically as dimensions were added
(6.6 pp at embedding-only → 9.6 pp at all groups on the 5-seed run). With
AdamW at 0.01 the gap is held to 6.9 → 9.8 pp, and the ordering of the groups
does not change, so the regularization did not silently rewrite the verdict.

| Feature set | dim | in-sample | held-out overall | in-scope | format gap | duration gap |
|---|---|---|---|---|---|---|
| embedding only | 512 | 90.7% | 83.8% | 88.2% | 10.3 pp | 7.7 pp |
| + tempo | 521 | 92.5% | **85.1%** | **89.3%** | 10.5 pp | 7.3 pp |
| + articulation | 523 | 92.9% | 84.8% | 88.9% | 10.2 pp | 6.3 pp |
| + dynamics | 526 | 93.0% | 85.0% | 89.3% | 10.5 pp | 5.8 pp |
| + key | 530 | 93.3% | 84.7% | 88.9% | 11.0 pp | 6.0 pp |
| + spectral | 536 | 93.7% | 84.0% | 88.2% | 12.9 pp | 5.9 pp |
| + stillness (all) | 539 | 93.8% | 84.0% | 88.2% | 12.8 pp | 5.6 pp |

Read as a ladder, the per-group effect is the difference against the previous
rung, not the Δ column against embedding-only:

- **Tempo — retained.** +1.3 pp overall, +1.1 pp in-scope. The only group whose
  gain survives seed averaging, and the one D18 predicted from mechanism
  (60% of STACATO sits in one folded 10 BPM band) rather than hope.
- **Articulation — dropped.** −0.3 pp overall, −0.4 pp in-scope. `hpss_ratio`
  and `attack_sharpness` restate what the embedding and tempo already capture;
  see the redundancy note below.
- **Dynamics — dropped.** +0.2 pp overall, +0.4 pp in-scope, within split noise,
  and the one group D17 explicitly flagged: STILL is mastered 3.8 dB quieter
  than FLOWING, so `lufs` risks turning the model into a loudness-war detector.
- **Key — dropped.** −0.3 pp overall, −0.4 pp in-scope. Consistent with D19's
  finding that `mode` is the weakest thing in the group; re-running without
  `mode` did not change the sign, so the whole group goes.
- **Spectral — dropped.** −0.7 pp overall, −0.7 pp in-scope, the largest
  negative of the set, and it widens the format gap from 11.0 to 12.9 pp.
- **Stillness — dropped.** Flat (0.0 pp both ways). D16's +0.019 AUC estimate
  did not survive the move from pulseless-AUC to held-out accuracy on the whole
  library; the pair separates STILL from pulseless FLOWING, which the labels
  already encode, and adds nothing on top.

**Redundancy (8.9).** `onset_rate`, `hpss_ratio` and `attack_sharpness` were
suspected of collinearity before any were added. Confirmed on the library:
`hpss_ratio` correlates with `attack_sharpness` at 0.71 and with `onset_rate`
at 0.58. Tempo's group carries `onset_rate` and `beat_confidence`, so the
articulation group is largely a restatement of it, which is exactly what the
flat-to-negative rung above shows.

**LYRICAL (8.10).** Excluded from the success criteria throughout: the in-scope
column above drops LYRICAL from both the true and predicted labels, and the
headline retention decision is made on that column. LYRICAL remains a train
label so the model can still distinguish it from the others.

**Stillness absence handling (8.11).** `decay_time` is `None` on 19 of 1011
tracks. The vector encodes that as a zero plus an explicit `decay_time_defined`
indicator, never a substituted value — the same no-imputation rule the rest of
the change enforces.

**Leak test (8.7).** `test_tag_availability_alone_cannot_beat_the_base_rate`
still passes: availability bits alone reach exactly the 0.5 base rate, and the
audio-only feature vector carries no tag-availability column to leak through.
No integration step changes that property, because no group adds a tag-derived
or availability-carrying dimension.

### D21: Final validation — the change's number, measured on the reference partition

Task 10.3 requires the final figure on the *same* partition as the reference
baseline — the stored `holdout` table — rather than on a freshly hashed split.
Run with `cargo run --release --example feature_integration -- --db <db> --holdout`,
which trains the shipped feature set (embedding + tempo, per [`RETAINED_GROUPS`])
on the 735 in-holdout tracks and scores the 182 held out:

| Feature set | dim | in-sample | held-out overall | format gap | duration gap |
|---|---|---|---|---|---|
| B. audio-only (baseline) | 512 | 91.4% | 80.2% | 11.2 pp | 16.9 pp |
| **embedding + tempo (post-change)** | 521 | 92.1% | **80.8%** | 14.7 pp | **4.4 pp** |

In-scope held-out top-1 (excluding LYRICAL) is 86.7%. The two stratifications
moved in opposite directions, and only one of them means anything:

- **The duration gap collapsed — 16.9 pp to 4.4 pp.** At baseline the model's
  accuracy swung almost 17 points across duration buckets; it was over-reading
  track length. With tempo in the vector that swing is 4.4 pp. The `200-400s`
  bucket — the largest stratum and the one where the baseline was weakest —
  rose from 74.7% to 78.9%. This is the confound reduction the change was
  written to produce.
- **The format gap widened — 11.2 pp to 14.7 pp — and it is noise.** `m4a`
  (n=153) is unchanged at 78.4%; the whole movement is `mp3` (n=29) going from
  89.7% to 93.1%, which is exactly one track. A 29-track stratum cannot support
  a 3.4 pp reading, and the format gap is quoted over it regardless because
  the stratification is inherited from the baseline.

The overall gain — +0.6 pp — is smaller than the +1.3 pp D20 measured on the
seed-averaged deterministic split, and it is a single split rather than an
average over ten, so it is within split luck. The honest headline is therefore
not "tempo raised accuracy a lot" but "tempo raised accuracy a little and
removed most of the duration confound". The `--holdout` comparison reports the
retained groups only; measuring all six groups there would report a feature set
the shipped classifier never uses.

**Sample queries (10.4).** The queries that motivate the change are the
rhythmic and production ones, where the CLAP embedding scored 0.28–0.52. The
ranking is still embedding similarity, so the improvement is the filter
surface, not the score: a rhythmic or production query can now say what it
means and have it apply to all 1011 tracks rather than the 186 that carry tags.

- `curria search "tibetan singing bowls" --has-pulse false` returns only STILL
  tracks, every explanation opening with "no pulse" — the texture query now
  has a predicate that expresses its subject.
- `curria search "driving percussion" --tempo 120-135` returns tracks at
  124, 130 and 120 BPM computed — the exact band D18 found to be 70% STACATO.
- `curria search "warm melodic" --camelot 8A` returns only tracks whose
  *computed* key maps to 8A, so harmonic mixing works where no key tag exists.
- `curria search "punchy club" --min-dynamics 8` surfaces STACATO-class
  material, including a track where the computed 125 BPM agrees with its tag.

**Tempo filtering (10.5).** Verified directly: a tempo band returns only
tracks whose computed tempo falls inside it, a pulse filter returns only
tracks the estimator gave a tempo to, and a Camelot filter returns only the
requested wheel position — each read off the `*` columns, never the tag
columns, and each omitting tracks whose relevant feature is undefined.

**Test suite (10.7).** `cargo test` passes in full: 138 unit tests in the
library target, 138 in the binary target, and 43 integration tests, with 2
integration tests ignored; zero failures. The leak test and the stratified
evaluation guards inherited from `eliminate-feature-confounds` are among them.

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

## Housekeeping

**Analysis cost (11.1).** One-time and version-gated. The initial v1 pass
cost 162 s wall / 19 min CPU / 704 MB at 10 workers (D12); the v2 pass over
the full library cost 129 s wall / 1.05 GB (D17). Recomputing is opt-in-by-version:
a bump to [`FEATURE_VERSION`] invalidates every stored feature row, and the
next `curria analyze` recomputes it, so no manual deletion or flag is needed.

**No data committed (11.2).** The repository tracks only synthetic fixtures
under `tests/fixtures/audio/`; example invocations take `<db>` as an argument,
and no `.db`, audio, embedding or feature-record file is tracked. The design
record quotes a handful of track filenames as spot-check evidence, without any
filesystem path, so the private library is never nameable from this repo.

**Retained and dropped groups (11.3).** Recorded in D20: the tempo group is
retained as [`RETAINED_GROUPS`] and the other five (key, loudness, dynamics,
onset/attack, spectral) are dropped, each with its measured per-group effect
listed against its retention decision.

## Open Questions

- What tolerance defines "agreement" against tag BPM? ±2% is conventional, but Traktor values may be rounded, which would inflate apparent error.
- Should `beat_confidence` be calibrated to something interpretable, or left as a raw estimator score? Calibration needs labelled pulse/no-pulse examples, which do not currently exist — though the STILL folder is a reasonable proxy.
- Is a vocal-presence proxy worth including given LYRICAL is explicitly out of scope? It may still help FLOWING versus STILL.
