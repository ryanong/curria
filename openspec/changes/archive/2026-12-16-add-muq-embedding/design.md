## Context

See proposal.md for motivation. What shapes the approach:

- `track_embeddings` holds one row per track with a single `analyzer_version`. Bumping `embedding::VERSION` recomputes CLAP for the whole library.
- `EMBEDDING_DIM` (512) is assumed by the feature vector, the trained model, attribution and the CLI.
- `ModelRepository::latest` decodes weights before `ensure_compatible` runs. With a wider input, an old model would fail with "Weight data size mismatch" instead of the intended "run `curria train`" message.
- `ort` is already a dependency. Its CoreML support sits behind the opt-in `coreml` feature, because CoreML measured slower than the CPU for CLAP.

A prototype outside the repo settled the main unknown. MuQ exports to ONNX, matches the PyTorch model on real tracks (cosine 1.0000 over 30 tracks), and gives identical output from Rust with the pinned `ort` version.

## Goals / Non-Goals

**Goals:**
- Reproduce the prototype's LYRICAL gain inside Curria's own evaluation.
- Leave every CLAP-based behaviour bit-identical.

**Non-Goals:**
- A general plug-in system for embeddings. Two is not a pattern.
- Tag groups, and treating an untagged track as "unknown" rather than "no". Both are a separate change.
- Changing the readiness bar or how separability is measured.
- Replacing CLAP's text search.

## Decisions

### 1. Use MuQ, alongside CLAP

LYRICAL average precision, all from the same 917 tracks and folds, in a prototype classifier that is not Curria's head:

| Model | Alone | With CLAP |
|---|---|---|
| CLAP | 0.382 | – |
| MERT v1 95M | 0.385 | 0.431 |
| MAEST 30s | 0.456 | 0.468 |
| **MuQ large** | **0.535** | **0.545** |

In Curria's own head, with artists kept apart, MuQ alone scores 0.439 and CLAP + MuQ 0.467, so CLAP stays in the input. It is already computed, and on genre tags (a rough proxy for other kinds of tag) the pair scored 0.235 against 0.215 for MuQ alone.

*Alternative:* MuQ-MuLan has a text side and might replace CLAP entirely. It is untested, so it stays a possible later change.

### 2. Export one self-contained ONNX graph

The graph takes 24 kHz mono audio, `[batch, 240000]`, and returns `[batch, 1024]`: hidden states 4–8 averaged over time and layers. The log-mel front end is inside the graph, so Rust has no second mel implementation to keep in step. Layers above 8 are not needed, which cuts the file from 1.3 GB to 896 MB.

Layers 4–8 were fixed before any scores were seen, so the choice is not tuned to these labels.

*Rejected:* int8 quantization. It produced unusable embeddings (cosine as low as 0.12) and was barely faster.

### 3. The model file is produced by a script and read from disk

`scripts/export_muq.py` pins its dependencies and writes `~/.curria/models/muq-large-l4-8-v1.onnx`. Curria looks for it there. If it is missing, commands that need it fail before any work starts, naming the path and the script.

*Alternative:* host the file on Hugging Face and download it as CLAP does. This is nicer for a second machine but needs an account and a public upload. It can be added later without changing anything else.

### 4. Store track-level vectors only, in their own table

```
muq_track_embeddings(track_id PK → tracks ON DELETE CASCADE,
                     embedding BLOB, window_count, muq_version, created_at)
```

The stored vector is the mean of the track's window embeddings, scaled to unit length.

- *Why not a column on `track_embeddings`:* the two have separate versions and can exist independently.
- *Why not per-window rows:* nothing reads them. Keeping sections separate gave no reliable gain in testing. The cost of being wrong is one 45-minute re-run.

### 5. A separate version for MuQ

`MUQ_VERSION` covers the model file, window placement and MuQ's resampling. `embedding::VERSION` is not bumped, so no CLAP embedding is recomputed. Chunk placement feeds both, so a change there must bump both; the increment rule in `src/embedding/mod.rs` will say so.

### 6. Ingest computes only what is missing

The plan records, for each track, which embeddings it needs. Windows are decoded once and shared. MuQ's input comes from resampling the existing 48 kHz window to 24 kHz with the pinned band-limited resampler. Everything computed for a track commits in one transaction.

Each worker keeps its own CLAP session. MuQ has **one** session shared behind a mutex, because a copy per worker would cost about 1 GB each while competing for the same GPU. The existing spec already allows exclusive locking.

### 7. MuQ runs on CoreML on macOS, one window at a time

| Configuration (M4) | Six windows |
|---|---|
| CPU, 8 threads | 5.7 s |
| CoreML, `NeuralNetwork`, CPU + GPU, batch 1 | **2.05 s** |
| CoreML, `MLProgram` | no usable result |

CoreML output matched the CPU (cosine 1.00000, largest difference 0.005). These CoreML figures come from Python, so a task repeats them from Rust before CoreML becomes the default.

`ort/coreml` becomes a macOS-only dependency feature. Curria's own `coreml` feature keeps its current meaning, which is to offer CLAP to CoreML. If CoreML cannot load the model, MuQ falls back to the CPU and says so.

### 8. Feature vector: CLAP ++ MuQ ++ computed features

Both embeddings enter at unit length, with no fitted statistics.

| Scaling | LYRICAL | Overall top-1 |
|---|---|---|
| **Unit length, both** | 0.467 | **0.846** |
| MuQ standardized, then divided by 32 | 0.489 | 0.840 |
| Both standardized | 0.372 | 0.800 |

Ordinary standardization throws most of the gain away. The second row is within noise of the first and would need statistics stored with each model.

The layout descriptor becomes `clap:512+muq:1024@v1+tempo[...]`. Carrying `MUQ_VERSION` in it means a model trained on an older MuQ is refused by the existing layout check, with no new column.

### 9. Check compatibility before decoding weights

`ModelRepository::latest` compares the stored version and layout before it builds the classifier. Models with no recorded layout (embedding-only, from before layouts existed) are now incompatible too, so the special case that accepted them is removed.

### 10. CLAP still answers "which tracks are similar?"

Share of tracks whose nearest neighbour has the same label:

| | FLOWING | LYRICAL | STACATO | STILL |
|---|---|---|---|---|
| CLAP | 0.85 | 0.25 | 0.77 | 0.71 |
| MuQ | 0.83 | 0.20 | 0.75 | 0.48 |
| Both | 0.84 | 0.22 | 0.73 | 0.66 |

MuQ's advantage appears once a classifier is trained on it, not in raw similarity. `EvalSample` therefore carries both embeddings, and separability reads only CLAP's.

## Measured in Curria (tasks 5.1 and 5.2)

Topping up a copy of the real library gave all 1,011 tracks a MuQ embedding and left every stored CLAP vector identical. It took about 46 minutes of active time on an M4 (8,152 windows), excluding gaps while the machine slept.

`examples/feature_integration.rs --compare-muq`: 917 labeled tracks, 31 paired splits, production training settings. Splits are random, not kept apart by artist. Recall and precision are at a fixed 0.5 threshold, not the calibrated one; average precision needs no threshold.

| Label | Metric | CLAP + tempo | CLAP + MuQ + tempo | Change |
|---|---|---|---|---|
| FLOWING | recall | 88.3% | 87.9% | -0.4 |
| | precision | 88.4% | 89.1% | +0.7 |
| | average precision | 93.6% | 94.5% | +0.9 |
| LYRICAL | recall | 11.3% | 26.7% | **+15.4** |
| | precision | 43.8% | 58.4% | **+14.6** |
| | average precision | 34.3% | 45.6% | **+11.3** |
| STACATO | recall | 84.5% | 83.9% | -0.6 |
| | precision | 89.6% | 86.4% | **-3.2** |
| | average precision | 93.6% | 94.1% | +0.5 |
| STILL | recall | 87.1% | 86.6% | -0.4 |
| | precision | 80.1% | 81.4% | +1.3 |
| | average precision | 90.6% | 90.4% | -0.2 |

Overall top-1 rises from 84.9% to 86.0%. Weights start from random values, so repeated runs differ by a few tenths of a point.

**Decision (2026-12-16):** go ahead, accepting the STACATO precision drop for now.

**To revisit: label cut-offs.** Its own change, after this one.

Scoring each half of the held-out tracks at the cut-off the other half chose, over the same 31 splits:

| Label | Recall | Precision |
|---|---|---|
| FLOWING | 93.0% → 92.2% | 85.1% → 85.6% |
| LYRICAL | 40.2% → 37.8% | 23.3% → 34.1% |
| STACATO | 81.9% → 81.2% | 86.6% → 85.5% |
| STILL | 82.1% → 83.6% | 80.9% → 81.7% |

- Calibration recovers most of STACATO's loss: -1.1 points of precision instead of -3.2 at 0.5.
- Calibrated cut-offs swing with the split and the random starting weights. LYRICAL has about 16 held-out examples to choose one from.
- `curria train` and `curria readiness` print each label's calibrated cut-off beside recall and precision measured at 0.5, and the readiness verdict uses those 0.5 figures too. `curria classify` applies the calibrated cut-off, so the printed figures do not describe what it does. This predates MuQ.

## Before and after on the library copy (task 7.3)

One `curria train` each, on the same 917 tracks and the same single split. Recall and precision are the printed ones, so at 0.5.

| Label | Cut-off | Recall | Precision | Verdict |
|---|---|---|---|---|
| FLOWING | 0.55 → 0.30 | 89.4% → 86.7% | 82.8% → 85.2% | ready → ready |
| LYRICAL | 0.20 → 0.10 | 16.7% → 38.9% | 75.0% → 70.0% | gated → gated |
| STACATO | 0.30 → 0.70 | 86.2% → 86.2% | 96.2% → 86.2% | ready → ready |
| STILL | 0.30 → 0.35 | 69.6% → 65.2% | 76.2% → 83.3% | ready → ready |

LYRICAL now clears the recall margin it used to fail, and is gated only by separability (0.21 against 0.50), which is still measured on CLAP. `classify --all` stored 60 provisional LYRICAL suggestions, against 19 before.

## Risks / Trade-offs

- **[The gain is smaller inside Curria than in the prototype]** → Task 5 runs Curria's own evaluation over repeated splits, and the change is dropped if it fails the stated bar. This matters because training on both embeddings only happens if it earns its place.
- **[Results come from one library and four labels]** → Scores were stable across repeats and with artists kept apart, but MuQ's value for other kinds of tag is unproven.
- **[CoreML leaves large temporary files]** → Prototype runs left several GB in the system temp folder. Task 2 measures this from Rust, uses `~/.curria/coreml-cache`, and must show that repeated runs do not accumulate.
- **[GPU output may not be bit-identical between runs]** → CLAP's bit-identical guarantee is untouched. MuQ's is stated as a tolerance.
- **[Without CoreML, the first run is slow]** → About two hours for 1,011 tracks on the CPU. It is resumable, and the cost is reported first.
- **[The export depends on old Python packages]** → Versions are pinned in the script, and the finished file does not depend on them.

## Migration Plan

1. Run the export script once.
2. `curria ingest` computes MuQ for existing tracks. It can be interrupted and resumed.
3. `curria train`, then `curria classify --all`.

**Rollback:** the new table is additive, so an older build ignores it. Older builds will refuse a model trained by the new one, so retrain after going back.
