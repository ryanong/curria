## Why

The classifier currently learns from signals that have nothing to do with how music sounds.

Two confounds are live in the shipped pipeline, and both correlate with the user's labels:

**1. Tag provenance.** `build_feature_vector` (`src/classifier.rs:161-182`) concatenates tag-derived BPM and a 24-dim key one-hot onto the CLAP embedding, with sentinel imputation for missing values (`bpm_normalized = 0.5` exactly, key = 24 zeros). Missingness is not random — it is determined by acquisition source:

| Signal | Coverage | Determined by |
|---|---|---|
| tag `bpm` | 186/1011 | `NOT is_m4a` — 175/176 mp3, 11/11 aiff, **0/823 m4a** |
| `iTunNORM` | 808/1011 | `is_m4a` — 808/823 m4a, **0/188 everything else** |

The BPM case is effectively a single bit: 823 tracks receive the sentinel `0.5` and 186 receive a real value, so the dimension encodes container format almost perfectly.

And acquisition source predicts the label. Over the 917 labeled tracks:

| | FLOWING | LYRICAL | STACATO | STILL |
|---|---|---|---|---|
| base rate | 60.3% | 8.8% | 14.2% | 16.7% |
| given mp3 | 65.6% | **0.6%** | **24.5%** | 9.2% |
| given m4a | 59.2% | 10.6% | 11.9% | 18.3% |

A linear layer can detect the sentinel value and use it as a 1-bit shortcut toward STACATO and away from LYRICAL. The reported 80.2% held-out accuracy was measured with this active, on a split sharing the same format distribution, so its true value is unknown.

**2. Duration-dependent embedding noise.** `audio.rs` samples a fixed 4×10s at 25/40/55/70% of duration. Because track lengths span 110s–4294s, the fraction of audio actually heard collapses from 23.0% to 3.1%:

| Duration | n | % heard |
|---|---|---|
| <200s | 33 | 23.0% |
| 200-400s | 576 | 13.4% |
| 400-600s | 334 | 8.6% |
| 600-900s | 49 | 5.8% |
| >900s | 19 | 3.1% |

The mean embedding is therefore a noisier estimate for long tracks than short ones — and duration correlates with label (STILL 548s, FLOWING 401s, STACATO 348s, LYRICAL 303s). The noise level itself becomes a label-correlated artifact.

Both are the same class of bug: a property unrelated to sound leaks into feature space and correlates with the answer. Neither can be measured, let alone fixed, while the current evaluation reports a single confounded accuracy number. This change removes both confounds and installs the guards needed to keep them out.

## What Changes

- **BREAKING** Remove tag-derived features from the classifier. Model input becomes audio-derived only (512-d CLAP embedding). `FEATURE_DIM` drops 537 → 512, invalidating all stored models; retraining is required.
- **BREAKING** Store per-chunk embeddings instead of a single mean vector. The `embeddings` table gains one row per chunk with `chunk_index` and `offset_secs`; the track-level mean becomes derived. All existing embeddings are invalidated; full re-ingest is required.
- **Adaptive chunk count**: `clamp(floor(duration_secs / 45), 4, 16)` chunks per track instead of a fixed 4, yielding a flat ~21% coverage across duration buckets rather than 23%→3.1%. Cost is 2.0× (4,044 → 8,154 CLAP passes; ~8min → ~16min on this library).
- **Widened sampling span** from 25%-70% to 5%-95% of duration, so intros, builds, drops and outros become reachable. Free — no additional compute.
- **`analyzer_version` column** on embeddings so chunking or front-end changes invalidate stored vectors explicitly, with resumable re-ingest rather than silent staleness.
- **Homogeneity score** per track (mean pairwise cosine between a track's own chunks), measuring whether a track holds one mood or travels.
- **Max-pool ranking** in search alongside mean-pool, enabling "has a section that sounds like X" and reporting which offset matched.
- **Extended tag extraction** — `year`, `composer`, `album_artist`, `track_number`, `disc_number` — routed exclusively to display and filtering. Tags are explicitly forbidden as model inputs.
- **Tag provenance in display**: values sourced from file tags are marked as such, so users can tell an asserted tag from a measurement.
- **Three evaluation guards** as tests (not spec requirements): a leak test that trains on metadata-availability bits alone and asserts accuracy stays at base rate; format-stratified held-out accuracy; duration-stratified held-out accuracy.

## Capabilities

### New Capabilities

None. This change removes confounds from existing capabilities; the computed audio features that will eventually replace tag-derived BPM and key arrive in a follow-up change.

### Modified Capabilities

- `audio-ingestion`: fixed 4-chunk averaging into a single embedding becomes adaptive per-chunk storage with a widened span, `analyzer_version`, and a homogeneity score
- `taxonomy-training`: the requirement mandating concatenation of BPM and key one-hot features is replaced by a prohibition on tag-derived model inputs
- `library-import`: `TrackMetadata` gains five tag fields, with an explicit constraint that tag-derived fields serve display and filtering only
- `semantic-search`: ranking gains max-pool over per-chunk embeddings and matched-offset reporting; display marks tag-derived values as tag-sourced

## Impact

**Code**
- `src/classifier.rs` — remove `METADATA_FEATURES`, `build_feature_vector` metadata path, `encode_musical_key`; `FEATURE_DIM` becomes `EMBEDDING_DIM`
- `src/commands/train.rs`, `src/commands/classify.rs` — drop BPM/key arguments from feature construction
- `src/audio.rs` — replace `CHUNK_POSITIONS` constant with adaptive placement derived from duration
- `src/store.rs` — `embeddings` schema migration to per-chunk rows; add `analyzer_version`, `homogeneity`; extend `tracks` with five tag columns
- `src/import.rs` — read the additional `lofty` tag fields
- `src/search.rs`, `src/commands/search.rs` — mean-pool and max-pool ranking, matched offset, tag provenance in output
- `src/commands/ingest.rs` — duration-weighted progress, `analyzer_version` skip logic
- `tests/` — leak test, format-stratified eval, duration-stratified eval

**Data**
- Full re-ingest required (~16 min for 1011 tracks on Metal; ~3h for a 10k library). Resumable.
- Retraining required. Stored models are unloadable at the new feature dimension and must be rejected with an actionable error rather than silently misinterpreted.
- Embedding storage grows from ~2KB to 8-32KB per track (~2MB → ~16MB for this library).

**Measurement**
- Reported accuracy will likely **drop** once the shortcut is removed and evaluation is stratified. This is the intended outcome: the new number is trustworthy and the old one was not. It must not be read as a regression.

**Dependencies**

None added. Adaptive chunking and per-chunk storage reuse the existing `src/mel.rs` front-end and ONNX encoders.

## Non-Goals

- **Computed audio features** (tempogram, chroma/key sequence, HPSS ratio, LUFS, crest factor, spectral statistics). These are the replacement for tag-derived BPM and key, and land in the immediate follow-up change `computed-audio-features`. They are excluded here so that the effect of removing the confounds can be measured on its own — if both changes shipped together, an accuracy movement could not be attributed to either.

  **This change is explicitly a prerequisite, not a standalone improvement.** It removes a tag-derived tempo feature that carried real information for 186 tracks and replaces it with nothing. Tempo returns with 100% coverage in the follow-up change, and the 186 tag BPM values plus 166 Traktor beatgrids are retained as its validation set rather than discarded. The two changes should be planned and reviewed as a pair.
- **Fixing LYRICAL.** At 81 examples, 98.8% single-source, and genuinely context-dependent even for human annotators, it is out of scope. Success is not measured on LYRICAL.
- **Content-aware chunk placement** (one chunk per detected musical section). Strictly better in principle but depends on structural segmentation from the computed-features change. Blind uniform placement is the honest baseline that work would need to beat.
- **Hybrid feature-space scoring in search.** Requires computed features.
- **Raising the 16-chunk cap.** Tracks over ~13 minutes degrade below flat coverage (12.3% in the >900s bucket). This affects 19 files and is an accepted trade-off.
