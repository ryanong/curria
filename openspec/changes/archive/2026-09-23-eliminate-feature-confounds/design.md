## Context

`curria` classifies a 1011-track library into the user's four mood folders (FLOWING, LYRICAL, STACATO, STILL) using a linear head on frozen CLAP embeddings. A recent run reported 80.2% held-out top-1 accuracy. Investigation of the library showed that number cannot be trusted, because two label-correlated confounds are active in the pipeline.

This design supersedes decision **D4 (Metadata augmentation of embeddings)** from `openspec/changes/archive/2026-06-17-dj-music-classifier/design.md:46-50` and the corresponding requirement at `openspec/specs/taxonomy-training/spec.md:18`.

D4's observation was correct: BPM genuinely separates this taxonomy (STILL 76.6, FLOWING 91.0, STACATO 121.9 mean BPM). Its delivery mechanism was not. The phrase "when available" concealed the fact that availability is decided by where the file was purchased:

```
        D4's MODEL                          THE ACTUAL DATA
        ══════════                          ═══════════════

   tag BPM ──┐                        tag BPM present ⟺ is_mp3
   tag key ──┼──▶ concat ──▶ head            │
   CLAP 512 ─┘   "when available"            ▼
                                      P(STACATO | mp3) = 24.5%  vs 14.2% base
                                      P(LYRICAL | mp3) =  0.6%  vs  8.8% base

                                      ⇒ "availability" is itself a label signal
```

The current implementation makes this maximally exploitable: `src/classifier.rs:174` imputes missing BPM as exactly `0.5` and `src/classifier.rs:189-191` imputes missing key as 24 zeros. Both are exactly-detectable sentinels, so a single linear layer can read "was this file tagged" straight out of the feature vector.

A structurally identical second confound exists in the embedding front-end. `src/audio.rs:10-13` samples a fixed 4×10s window at 25/40/55/70% of duration. With durations spanning 110s to 4294s, the fraction of audio observed varies 23.0% → 3.1%, so embedding estimation noise is a function of duration — and duration correlates with label (STILL 548s vs LYRICAL 303s).

## Goals / Non-Goals

**Goals:**
- Remove tag-derived inputs from the model entirely; model input becomes audio-derived only
- Make observed-audio fraction approximately constant across track durations, so embedding noise stops tracking duration
- Preserve tag data for display and filtering, where partial coverage is honest and harmless
- Make evaluation trustworthy: stratified by the confounding variables, plus an explicit leak test
- Make front-end changes explicit rather than silent via `analyzer_version`
- Unlock per-chunk retrieval ("this track has a section that sounds like X")

**Non-Goals:**
- Computing BPM, key, loudness or spectral features from audio (separate change)
- Improving LYRICAL accuracy
- Content-aware chunk placement
- Hybrid feature-space scoring in search
- Preserving backward compatibility of stored embeddings or models

## Decisions

### D1: Tags are display and filter data; only audio-derived values may enter the model

**Supersedes D4.** `build_feature_vector` loses its metadata path. `FEATURE_DIM` becomes `EMBEDDING_DIM` (537 → 512).

The rule is architectural, not a tuning choice: **a feature may enter the model only if it is available for every file by construction.** Audio is always present, so audio-derived features always have 100% coverage and the missingness question cannot arise. Tag-derived features have coverage determined by file provenance, so they can never satisfy this.

Alternatives considered:

| Option | Why rejected |
|---|---|
| Missingness indicator column | Makes the leak *explicit and stronger*. The model gets a clean 1-bit provenance feature. Standard advice for missing-at-random data; actively harmful when missingness is label-correlated. |
| Impute from cohort mean | The sentinel becomes less obvious but not undetectable, and the imputed value still carries provenance information. Cosmetic. |
| Drop tracks lacking tags | Would discard 825 of 1011 tracks, and non-randomly — 98.8% of LYRICAL would survive but only 69.2% of STACATO. Changes the label distribution. |
| Keep tags, correct with propensity weighting | Defensible in principle, but requires modelling the provenance mechanism and adds machinery far exceeding the value of 25 dimensions. |
| Keep BPM only, drop key | BPM is the *most* provenance-determined of the two (coverage identical to `is_mp3`). Backwards. |

The 186 tagged BPMs and 166 Traktor beatgrids are retained as **validation data** for the future tempo estimator. That is a strictly better use for them than model input: ground truth to check an estimator against, rather than a partially-observed feature.

### D2: Adaptive chunk count, `clamp(floor(duration_secs / 45), 4, 16)`

| Scheme | CLAP passes | vs today | Coverage across buckets |
|---|---|---|---|
| fixed 4 (today) | 4,044 | 1.0× | 23.0% → 3.1% |
| 1/60s, cap 8 | 5,848 | 1.4× | more uniform |
| **1/45s, cap 16** | **8,154** | **2.0×** | **23.0 / 20.5 / 21.2 / 21.2 / 12.3%** |
| 1/30s, cap 16 | 11,853 | 2.9× | marginal gain over 1/45s |

The justification is **comparability, not coverage**. A flat ~21% means every track's mean embedding is an equally noisy estimate, which is what removes duration from the feature space. Hearing more audio is a secondary benefit.

The function is pure in `duration_secs`, so chunk placement stays fully deterministic and reproducible — spec scenarios assert against the formula rather than a hardcoded 4.

The cap costs coverage on the 19 tracks over ~13 minutes (16 × 10s = 160s ceiling). Accepted: raising the cap to 32 would roughly triple total cost to serve 1.9% of the library.

### D3: Widen the sampling span to 5%-95%

The current 25%-70% window means the first quarter and last third of every track are unreachable — no search can surface an intro, a build, a drop or an outro. Widening is free and independent of D2 (span and density are separate knobs).

5%/95% rather than 0%/100% avoids leading silence and fade-outs, which `src/mel.rs` would otherwise encode as near-silent frames.

### D4: Per-chunk embedding rows; track mean becomes derived

```
  BEFORE                          AFTER
  ──────                          ─────
  embeddings                      embeddings
  ├─ track_id  PK                 ├─ track_id         ─┐ composite PK
  ├─ embedding BLOB (512 f32)     ├─ chunk_index      ─┘
  └─ chunk_count                  ├─ offset_secs
                                  ├─ embedding BLOB (512 f32)
  one mean vector, chunk          └─ analyzer_version
  vectors discarded
                                  track_embeddings (derived)
                                  ├─ track_id PK
                                  ├─ mean_embedding BLOB
                                  ├─ homogeneity REAL
                                  └─ chunk_count
```

Storage rises from ~2KB to 8-32KB per track (~2MB → ~16MB here; ~160MB for a 10k library). Trivial, and D5 of the original design — SQLite as sole persistence — still holds comfortably.

Keeping a derived mean means existing mean-pool search and the classifier read a single vector exactly as before, so this is additive at the consumer end despite being a breaking storage change.

Alternative considered: keep only the mean and recompute chunks on demand. Rejected — recomputation costs a full decode plus N CLAP passes, the same as ingest.

### D5: `analyzer_version` gates staleness

A single integer bumped whenever chunk placement, the mel front-end, or the encoder changes. Ingest skips rows at the current version and recomputes anything older, so `curria ingest` after an upgrade does the right thing without a flag, and remains resumable (as `src/commands/ingest.rs` already is).

Without this, a front-end change silently mixes embeddings computed under different regimes into one vector space — which is unfalsifiable from the outside and would corrupt search and training in ways that look like ordinary noise.

Models record the `analyzer_version` they were trained under and are rejected with an actionable error if it no longer matches, rather than being loaded against incompatible vectors.

### D6: Homogeneity as a first-class per-track value

`homogeneity = mean pairwise cosine similarity between a track's own chunk embeddings`.

Cheap (it is a by-product of already having the chunks), and it answers a real question for set-building: does this track hold one mood or travel across several? It also diagnoses its own embedding — a low-homogeneity track's mean vector is a poor summary of it, which is useful information when interpreting a classification.

It is a candidate model feature under D1 (audio-derived, 100% coverage), but is **not** wired into the classifier in this change. Adding it simultaneously with removing 25 dimensions would confound the before/after measurement that is the whole point.

### D7: Search ranks by both mean-pool and max-pool

Mean-pool answers "is this track, overall, like the query." Max-pool over chunks answers "does this track contain a moment like the query" — a different and often more useful question for a DJ. With per-chunk rows available, max-pool is free.

Results report the matched `offset_secs`, so a hit is actionable ("the part you want is at 4:10") instead of just a filename.

Default remains mean-pool to keep existing behaviour; max-pool is opt-in.

### D8: Tag provenance is surfaced in display

Per the settled decision: **computed values win for filtering, both are shown for display.** Since no computed values exist yet in this change, the display half lands now — tag-sourced values are marked as such, so the user can distinguish an asserted tag from a measurement. The filtering precedence rule takes effect when computed features arrive.

### D9: Evaluation guards are tests, not spec requirements

Three guards, all in `tests/`:

1. **Leak test** — train using *only* metadata-availability bits (`has_bpm`, `has_key`, `has_genre`) as features, assert accuracy does not exceed base rate by more than a tolerance. If it ever does, a provenance shortcut has re-entered the feature path.
2. **Format-stratified eval** — report held-out accuracy separately for mp3 and m4a. Divergence means the model is reading provenance.
3. **Duration-stratified eval** — report held-out accuracy by duration bucket. Divergence means duration-dependent noise survives.

Kept as tests rather than requirements because a spec asserting a *negative* statistical property would need a tolerance baked into normative text, and that tolerance is a judgment call that will move as the library grows. Tests can carry that judgment and be adjusted with a visible diff.

## Risks / Trade-offs

- **Reported accuracy will probably fall.** → Expected and correct. Record the pre-change confounded number (80.2%) alongside the post-change stratified numbers in the same summary so the comparison is explicit rather than looking like a regression. The honest read: the old number was unmeasurable, not good.

- **Removing 25 dimensions loses real signal, not only shortcut.** Tag BPM carries genuine tempo information for the 186 tracks that have it, and 166 of those carry Traktor beatgrids that may have been human-corrected. A from-scratch tempo estimator is unlikely to beat those values head-to-head on that subset. → Accepted knowingly, on the grounds that **coverage dominates per-track precision for a model feature**. A feature that is somewhat wrong on all 1011 tracks is worth more than one that is exactly right on 18% and a label-correlated sentinel on the other 82%: uncorrelated noise costs a little accuracy, whereas a label-correlated shortcut costs the model's validity. The information returns with full coverage in the follow-up `computed-audio-features` change, where those same 186 values become the validation set for the estimator.

- **This change makes the tool temporarily weaker.** Between this change and the follow-up, the classifier has strictly less information than before. → Deliberate. The interim state is measurable and the previous state was not. Mitigation is scheduling, not engineering: `computed-audio-features` should be queued before this change lands, and the pair reviewed together. The alternative — shipping both at once — destroys attribution, since an accuracy movement could be caused by the leak removal, the new features, or the two cancelling, and those imply different next moves.

- **2× ingest cost, and a mandatory full re-ingest.** → ~16 min here on Metal, ~3h for a 10k library. Resumable, and `analyzer_version` makes it automatic. Communicate the one-time cost clearly at ingest start.

- **All stored models become unloadable.** → Detect the dimension/version mismatch and fail with "Model was trained under analyzer version N; run `curria train` to retrain." Never attempt to load weights against a mismatched feature dimension.

- **Adaptive chunking makes cost per track variable**, so progress ETA based on track count becomes misleading. → Weight the progress bar by total duration rather than track count.

- **The 16-chunk cap leaves long tracks under-sampled** (12.3% for >900s). → 19 files; accepted. Revisit if the library gains many long-form tracks.

- **Homogeneity is defined over a variable number of chunks**, so its variance differs between a 4-chunk and a 16-chunk track. → Do not feed it to the model in this change (D6). If it is used later, account for chunk count.

- **The leak test could pass vacuously** if the availability bits happen to be uninformative in some future library. → It is a guard against regression in *this* library's known pathology, not a proof of general absence. Document its scope in the test.

## Migration Plan

1. Schema migration: new per-chunk `embeddings` table, derived `track_embeddings`, five new `tracks` columns, `analyzer_version` on embeddings and models.
2. Old embeddings are dropped rather than migrated — a mean vector cannot be decomposed back into chunks.
3. On first run post-upgrade, `curria ingest` sees `analyzer_version` mismatch on everything and recomputes. Resumable, so an interrupted run loses nothing.
4. `curria train` rejects stale models with an actionable message.
5. Rollback: revert the binary and restore the DB from a copy. There is no forward-compatible path for the new schema on old code, so the ingest banner should recommend backing up the DB first.

## Open Questions

- What tolerance should the leak test allow on 917 samples? A strict equality to base rate will flake; too loose and it stops catching anything. Probably needs an empirical run to set.
- Should `homogeneity` be exposed as a search filter in this change, or held until it has been sanity-checked against tracks the user knows to be single-mood versus travelling?
- Does the widened 5%-95% span change dedup behaviour? Near-duplicate detection at cosine > 0.97 currently compares mean vectors over the middle 45%; widening the span may separate edits that differ mainly in intro/outro, which is arguably more correct but will shift the 46 detected groups.
