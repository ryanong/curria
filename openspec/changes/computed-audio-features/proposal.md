## Why

`eliminate-feature-confounds` removes tag-derived BPM and key from the classifier because their availability is determined by file provenance (0 of 823 m4a files carry a BPM tag; 175 of 176 mp3s do), which correlates with the user's labels. That change deliberately leaves the model with strictly less information than before. This change restores that information — and considerably more — with 100% coverage, by measuring it from the audio instead of reading it from tags.

The signal being recovered is real. Over the 186 tracks that happen to carry BPM tags, mean tempo per folder is STILL 76.6, LYRICAL 80.0, FLOWING 91.0, STACATO 121.9. That separates the taxonomy more cleanly than anything the CLAP embedding currently provides — the recent full-library run scored 0.67–0.70 on instrument and texture queries ("tibetan singing bowls", "didgeridoo") but only 0.28–0.52 on rhythmic and production queries.

This matters because the user's four folders are fundamentally **articulation** categories, not timbre categories:

| Folder | What distinguishes it | CLAP's grip on it |
|---|---|---|
| STACATO | sharp, dense attacks | weak |
| FLOWING | sustained groove | weak |
| STILL | no pulse at all | weak |
| LYRICAL | foregrounded melody/voice | weak |

CLAP is strong at "what instruments and scene is this" and weak at "how is this articulated in time." Tempo, onset density, harmonic/percussive balance and pulse confidence attack that axis directly.

A secondary motivation is search quality. `--bpm-min/--bpm-max` currently filters over the 186 tracks that have tags and silently excludes the other 825. Computed tempo makes tempo filtering meaningful across the whole library.

## What Changes

- **New `audio-analysis` capability** — a single analysis pass over each track's audio producing a full feature record, stored in a new `audio_features` table keyed by track.
- **Tempo analysis**: a tempogram yielding `tempo_candidates` (ranked BPM hypotheses with strengths, making octave ambiguity explicit rather than silently resolved), `beat_confidence`, `tempo_stability`, and `onset_rate`.
- **Pulse absence is a first-class result.** Tracks with no detectable pulse MUST report low `beat_confidence` and MUST NOT be assigned a fabricated tempo. 139 of 153 STILL tracks carry no BPM tag, not through oversight but because drones and singing bowls have no tempo; emitting `93.4 BPM` for a Tibetan bowl recording would be worse than emitting nothing.
- **Key analysis**: per-window chroma matched against 24 major/minor profiles, producing `key_sequence` (key over time), `key_confidence`, `mode`, `modulation_count`, and a Camelot/Open Key representation for harmonic mixing.
- **Articulation and dynamics features**: `hpss_ratio` (harmonic vs percussive energy), `attack_sharpness`, `lufs`, `crest_factor`, `dynamic_range`.
- **Spectral features**: `spectral_centroid`, `rolloff`, `flatness`, `bandwidth`, `stereo_width`, `low_end_energy`.
- **Estimator validation against retained tag data.** The 186 tag BPM values and 166 Traktor beatgrids from `eliminate-feature-confounds` become the reference set. Octave-corrected agreement, raw agreement and octave-error rate MUST be reported before any tempo feature is wired into the classifier.
- **Computed features feed the classifier**, appended to the 512-d embedding. All satisfy the coverage-by-construction rule from that change's design D1.
- **Computed values win for filtering; both values shown for display.** New filters (`--tempo`, `--camelot`, `--min-dynamics`, `--has-pulse`) operate on computed values across all tracks. Display shows computed alongside tagged where both exist, marked by provenance.
- **Grounded search explanations**: a result can report why it matched ("124 BPM, high onset density, minor key") instead of a bare cosine score.
- **`analyzer_version` extends to features**, so a change to any estimator invalidates stored feature rows and triggers recomputation on the next run.

## Capabilities

### New Capabilities

- `audio-analysis`: a single shared analysis pass over decoded audio producing tempo, key, articulation, dynamics and spectral features for every track, with per-feature confidence and explicit representation of undefined values

### Modified Capabilities

- `taxonomy-training`: the classifier feature vector extends from audio-derived embedding only to embedding plus computed audio features; standardization statistics must be fit on the training split and persisted with the model
- `semantic-search`: filters gain computed-feature predicates operating at full coverage, computed values take precedence over tags for filtering, and results can report grounded match reasons
- `track-classification`: predictions may cite the computed features that drove them

## Impact

**Code**
- `src/analysis/` (new) — tempo, key, articulation, dynamics and spectral estimators over a shared STFT
- `src/mel.rs` — expose the STFT so all estimators share one transform rather than recomputing it
- `src/store.rs` — new `audio_features` table; `analyzer_version` extended to cover feature rows
- `src/classifier.rs` — feature vector becomes embedding plus standardized computed features; standardization parameters persisted with the model
- `src/commands/analyze.rs` (new) or an extension of `ingest` — run the analysis pass, resumable
- `src/commands/search.rs`, `src/search.rs` — computed-feature filters, precedence, match explanations
- `tests/` — estimator validation against the tag reference set; the leak test and stratified evaluations from the prior change must continue to pass

**Data**
- One `audio_features` row per track. Small relative to embeddings.
- Analysis requires a full decode per track. Decode dominates cost, so the pass should share decoding with ingest where possible rather than decoding twice.

**Dependencies**
- `rustfft` — already present
- Likely additions for resampling or filterbank work; HPSS and chroma can be implemented over the existing STFT without new dependencies

**Measurement**
- This is the change where accuracy is expected to *rise*, measured against the confound-free baseline established by `eliminate-feature-confounds`. Overall, format-stratified and duration-stratified figures must all be reported, and the leak test must still sit at base rate.

## Non-Goals

- **Beat-level grid export** or cue point generation for DJ software. Tempo is a feature here, not a playable grid.
- **Fixing LYRICAL.** Unchanged from the prior change: 81 examples, context-dependent even for human annotators, excluded from success criteria.
- **Content-aware chunk placement.** Structural segmentation from this change makes it possible, but it belongs to a later change that must beat the blind-uniform baseline.
- **Source separation / stem extraction.** Vocal presence, if attempted, should use a lightweight proxy rather than a separation model.
- **Replacing or deleting tag values.** Tags remain for display and as validation reference.
- **Fine-tuning CLAP.** Unchanged non-goal from the original design.
