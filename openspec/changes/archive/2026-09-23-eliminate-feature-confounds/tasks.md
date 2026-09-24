## 1. Baseline Capture (before changing anything)

- [x] 1.1 Record the current confounded held-out accuracy (80.2%) and per-label breakdown into a reproducible script under `tests/` or `scripts/`, so the pre-change number is recoverable and comparable later
- [x] 1.2 Write the format-stratified evaluation helper (held-out accuracy split by mp3 / m4a) and run it against the *current* model to quantify how much confounding already exists
- [x] 1.3 Write the duration-stratified evaluation helper (held-out accuracy by duration bucket) and run it against the current model
- [x] 1.4 Write the leak test: train a classifier using only metadata-availability bits (`has_bpm`, `has_key`, `has_genre`) as features and assert accuracy does not exceed base rate beyond a tolerance; set the tolerance empirically from an initial run and document its scope in a test comment

> Baseline for 1.1-1.3, measured with `cargo run --release --example
> baseline_confounds -- --db <old-schema library.db>` on the real 917-labeled-track
> library, using the stored `holdout` split (735 train / 182 held out) and 2000
> epochs at lr 0.01 (the shipped 100 @ 0.001 never fits — both variants collapse
> onto the 60.4% majority floor, which measures nothing):
>
> | feature set | dim | in-sample | held-out | format gap | duration gap |
> |---|---|---|---|---|---|
> | A. confounded (emb + BPM + key) | 537 | 93.7% | **78.6%** | 17.3 pp | 10.4 pp |
> | B. audio-only (emb) | 512 | 92.1% | **80.8%** | 14.7 pp | 15.9 pp |
>
> Majority-label floor: 60.4%. Removing the tag features *gained* 2.2 pp and
> narrowed the mp3-vs-m4a gap by 2.6 pp, so the tag columns were not carrying
> useful signal. The m4a/mp3 gap remains wide (78.4% vs 93.1%) on old
> fixed-4-chunk embeddings; whether adaptive chunking narrows it is section 8.
> The duration gap widening is driven by the 600-900s bucket (n=12), which is
> too small to read as a regression.

## 2. Remove the Tag Provenance Leak

- [x] 2.1 Delete `METADATA_FEATURES` and redefine `FEATURE_DIM` as `EMBEDDING_DIM` in `src/classifier.rs`
- [x] 2.2 Reduce `build_feature_vector` to the embedding only; remove the BPM normalization and sentinel default at `src/classifier.rs:172-175`
- [x] 2.3 Delete `encode_musical_key` and its zero-vector missing-key path at `src/classifier.rs:184-216`, plus any tests asserting the 24-dim encoding
- [x] 2.4 Update the call site in `src/commands/train.rs:97-101` to drop the `bpm` and `key` arguments
- [x] 2.5 Update the call site in `src/commands/classify.rs:52` to drop the `bpm` and `key` arguments
- [x] 2.6 Add a test asserting the feature vector is bit-identical for a track with full tags and the same embedding with all tags absent
- [x] 2.7 Run the leak test from 1.4 and confirm it now sits at base rate

## 3. Schema Migration

- [x] 3.1 Add an `analyzer_version` constant to the crate, with a documented rule that it increments on any change to chunk placement, mel front-end, or encoder
- [x] 3.2 Migrate `embeddings` to per-chunk rows: composite primary key `(track_id, chunk_index)`, plus `offset_secs`, `embedding` BLOB, `analyzer_version`
- [x] 3.3 Add a derived `track_embeddings` table: `track_id` PK, `mean_embedding` BLOB, `homogeneity` REAL nullable, `chunk_count`, `analyzer_version`
- [x] 3.4 Drop pre-existing embeddings during migration (a mean vector cannot be decomposed into chunks) and note this in the migration's user-facing message
- [x] 3.5 Add `album_artist`, `composer`, `year`, `track_number`, `disc_number` columns to `tracks`
- [x] 3.6 Add `analyzer_version` to the `models` table
- [x] 3.7 Update `Store` query methods for per-chunk reads and mean-only reads as separate paths, so mean-pool search does not load chunk rows
- [x] 3.8 Write a migration test: open a database created by the previous schema version, migrate it, and verify tracks and labels survive while embeddings are cleared

## 4. Adaptive Chunking

- [x] 4.1 Replace the `CHUNK_POSITIONS` constant at `src/audio.rs:10` with a function computing `clamp(floor(duration_secs / 45), 4, 16)` chunk positions evenly spaced across the 5%-95% span
- [x] 4.2 Unit test the chunk count formula at the boundaries: 150s → 4, 369s → 8, 720s → 16, 4294s → 16
- [x] 4.3 Unit test that chunk positions fall within the 5%-95% span and do not overlap
- [x] 4.4 Handle tracks too short to fit 4 non-overlapping chunks in the span: emit as many as fit, warn, proceed
- [x] 4.5 Unit test that chunk placement is deterministic — identical duration yields identical offsets across runs

## 5. Per-Chunk Embedding Storage

- [x] 5.1 Update the ingest path in `src/commands/ingest.rs` to persist one row per chunk with `chunk_index` and `offset_secs`
- [x] 5.2 Compute and store the derived track-level mean embedding, L2-normalized as today
- [x] 5.3 Compute and store `homogeneity` as the mean pairwise cosine similarity between a track's chunk embeddings; store `NULL` when fewer than two chunks exist
- [x] 5.4 Implement `analyzer_version` skip logic: skip current-version rows, recompute older-version rows without requiring a flag, preserve `--reprocess` as a force override
- [x] 5.5 Report the one-time recomputation cost to the user before work begins when an analyzer version upgrade is detected
- [x] 5.6 Change the progress bar and ETA to be weighted by total audio duration rather than track count
- [x] 5.7 Verify ingest remains resumable: interrupt mid-run, re-run, confirm no duplicate chunk rows and no lost work
- [x] 5.8 Reject models whose `analyzer_version` does not match the current one, with an actionable error naming the mismatch and directing the user to retrain

## 6. Extended Tag Extraction

- [x] 6.1 Extend `TrackMetadata` in `src/import.rs` with `album_artist`, `composer`, `year`, `track_number`, `disc_number`
- [x] 6.2 Read the five new fields via `lofty` so MP4 atoms, ID3v2, Vorbis comments and RIFF INFO are all covered
- [x] 6.3 Verify no imputed or placeholder value is substituted for absent tags — absent must persist as `NULL`
- [x] 6.4 Add a test asserting that re-importing a track with richer tags, without re-ingesting audio, leaves its classification unchanged
- [x] 6.5 Confirm no personally identifying tag content (e.g. the `account_id` email present in some MP4 atoms) is extracted into the database

## 7. Search Updates

- [x] 7.1 Split ranking in `src/search.rs` into mean-pool (default, loads `track_embeddings` only) and max-pool over chunks
- [x] 7.2 Add a `--match-section` flag to the search command that ranks by best single-chunk similarity
- [x] 7.3 Display the matched chunk's `offset_secs` as a timestamp for `--match-section` results
- [x] 7.4 Mark tag-sourced BPM and key values as tag-derived in the result table
- [x] 7.5 Add optional homogeneity display to search results, blank where undefined
- [x] 7.6 Verify mean-pool search latency stays under 1s and section search under 2s at 10k-track scale, using synthetic embeddings if needed

## 8. Validation on the Real Library

- [x] 8.1 Re-ingest all 1011 tracks; confirm 0 failures and that total chunk count matches the predicted 8,154
- [x] 8.2 Confirm the observed-audio fraction is approximately flat (~21%) across duration buckets, and record the measured figures
- [x] 8.3 Retrain on the same 80/20 split used for the 80.2% baseline; report overall, format-stratified and duration-stratified held-out accuracy
- [x] 8.4 Confirm the format-stratified gap has narrowed relative to the 1.2 baseline measurement
- [ ] 8.5 Confirm the duration-stratified gap has narrowed relative to the 1.3 baseline measurement — **did not narrow**, see below
- [x] 8.6 Report all numbers with the pre-change 80.2% alongside, framed so that a lower but trustworthy figure is not misread as a regression; exclude LYRICAL from success criteria per the proposal's non-goals
- [x] 8.7 Spot-check `--match-section` on a track with a known distinct section and verify the reported offset is correct
- [x] 8.8 Sanity-check homogeneity against tracks the user knows to be single-mood versus travelling
- [x] 8.9 Re-run dedup at the previous threshold and record how the 46 detected groups shift under the widened 5%-95% span (open question in design.md)

### Measured results

**8.1 Ingest.** 1011 succeeded, 0 failed, **8152** chunk embeddings (analyzer
version 2). Two short of the predicted 8,154: two tracks have tagged durations
of 315.011 s and 450.011 s, the only two in the library sitting a hair above an
exact multiple of 45 s. `extract_chunks` derives the count from the *decoded*
duration (`src/audio.rs:222`), which comes out fractionally under the tag, so
`floor(d/45)` lands one lower (7→6, 10→9). Benign, but it means chunk counts
are reproducible from decoded audio, not from the tag.

**8.2 Coverage.** Observed-audio fraction, 10 s chunks, all 1011 tracks:

| bucket | n | avg duration | old cov. (fixed 4) | new chunks | new cov. |
|---|---|---|---|---|---|
| <200s | 33 | 177 s | 23.0% | 4.0 | 23.0% |
| 200-400s | 576 | 309 s | 13.4% | 6.4 | 20.5% |
| 400-600s | 334 | 471 s | 8.6% | 10.0 | 21.2% |
| 600-900s | 49 | 694 s | 5.8% | 14.7 | 21.2% |
| >900s | 19 | 1729 s | 3.1% | 16.0 | 12.3% |
| **all** | **1011** | 404 s | **11.6%** | **8.1** | **20.7%** |

Flat at ~21% for everything under 900 s, as intended. The >900s bucket falls
to 12.3% because of the `MAX_CHUNKS = 16` cap — the accepted trade-off noted at
`src/audio.rs:26`, affecting 19 tracks.

**8.3-8.6 Accuracy.** All four cells below use identical code, the identical
stored `holdout` split (735 train / 182 held out, 917 labeled tracks) and 2000
epochs at lr 0.01, via `cargo run --release --example baseline_confounds`:

| embeddings | features | held-out | format gap | duration gap |
|---|---|---|---|---|
| fixed-4 | confounded (537-d) | 78.6% | 17.3 pp | 10.4 pp |
| fixed-4 | audio-only (512-d) | 80.8% | 14.7 pp | 15.9 pp |
| adaptive | confounded (537-d) | 78.0% | 13.8 pp | 16.4 pp |
| **adaptive** | **audio-only (512-d)** | **80.2%** | **11.2 pp** | 16.9 pp |

Majority-label floor: 60.4%. `curria train`'s own deterministic split (734/183)
gives 78.1% / 19.8 pp / 12.6 pp — the split, not the model, accounts for the
difference, which is why the table above fixes the split.

- **8.4 met.** The format gap narrows monotonically as confounds are removed:
  17.3 → 14.7 pp (dropping tag features) → 11.2 pp (adaptive chunking). m4a
  accuracy rose 75.8% → 78.4%; the residual gap is mp3 (n=29) still scoring
  89.7% against m4a's 78.4%, so format is not yet fully neutral.
- **8.5 not met.** The duration gap went 10.4 → 15.9 → 16.9 pp. It is dominated
  by tiny strata: even with the n≥10 filter the extremes are 200-400s (n=95,
  74.7%) and 600-900s (n=12, 91.7%). A 12-track bucket moves 8.3 pp per track,
  so this number is noise at this library size and should not be read as
  evidence either way. The coverage figures in 8.2 are the direct measurement
  that the duration-dependent sampling bias is gone.
- **8.6 framing.** The headline moves 80.2% → 80.2% (fixed-4 audio-only 80.8%
  → adaptive audio-only 80.2%, a 0.6 pp move, about one track on a 182-track
  split). The change was never expected to raise accuracy; it removes two
  shortcuts, and accuracy holding flat while the format gap falls 6.1 pp is the
  intended outcome. LYRICAL (n=81) is excluded from success criteria per the
  proposal's non-goals.

**8.7 Section search.** `search "solo piano" --match-section` surfaces two
tracks the mean-pool ranking misses entirely; the top one matches at `4:11`
with score 0.5741, above the mean-pool top score of 0.5541. Verified
mechanically against the stored chunk rows: that track is 420 s with 9 chunks
(`floor(420/45) = 9`) at 21.0 s … 388.5 s, and 4:11 = 251 s is chunk 5 at
250.7 s. Offsets span 5%–95% as specified.

**8.8 Homogeneity.** Range 0.475–0.968, mean 0.764, non-null for all 1011
tracks. The top of the distribution is sustained-texture material (field
recordings, drones, single-instrument meditation pieces: 0.955–0.968) and the
bottom is arranged, multi-section material (0.475–0.52). By label: STILL 0.778
highest, STACATO 0.759 lowest, FLOWING and LYRICAL 0.761 — ordered as expected,
but the spread across labels is only 1.9 pp, so homogeneity is a per-track
diagnostic, not a label proxy. The per-track extremes are worth a look by
someone who knows the library; query them locally with
`SELECT homogeneity, chunk_count FROM track_embeddings ORDER BY homogeneity`.

**8.9 Dedup.** 46 groups before → **47** after (9 file-hash + 18 metadata + 20
embedding-similarity, versus 19 embedding-similarity before). The widened
5%–95% span plus 2× the chunks changed the audio-similarity set by one group.
The design.md open question resolves as: negligible shift, no threshold change
needed. (The old figure is the recorded 46; it cannot be recomputed from this
tree, since opening the pre-migration database through `Store` clears the
legacy embeddings by design.)

## 9. Housekeeping

- [x] 9.1 Run the full test suite and confirm all tests pass
- [x] 9.2 Add the ingest banner recommending a database backup before the migrating run
- [x] 9.3 Confirm no real library paths, embeddings, or tag-derived personal data are committed with the change
