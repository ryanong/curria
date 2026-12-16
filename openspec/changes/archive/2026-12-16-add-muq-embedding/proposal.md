## Why

LYRICAL is the one label Curria cannot predict usefully, and changes to sampling, features and the classifier head barely moved it in testing. The embedding is the limit: CLAP was trained on general sound. MuQ, a model trained on music, separates LYRICAL much better from the same labels, so the improvement needs no new ratings.

Measured on the 917 labeled tracks with Curria's own training settings, each artist's tracks kept entirely in training or in testing (average precision, 5 folds × 3 seeds):

| Classifier input | FLOWING | LYRICAL | STACATO | STILL |
|---|---|---|---|---|
| CLAP (today) | 0.911 | **0.326** | 0.906 | 0.921 |
| CLAP + MuQ | 0.927 | **0.467** | 0.939 | 0.936 |

## What Changes

- **Add a second, music-trained embedding (MuQ) for every track.** `curria ingest` computes it from the same 10-second windows it already extracts.
- **Train and classify on CLAP and MuQ together.** Computed audio features are unchanged.
- **Keep CLAP for everything else:** text search, deduplication, homogeneity, separability and label suggestions. MuQ has no text side, and it made nearest-neighbour agreement worse for STILL (0.71 → 0.48).
- **Existing libraries are topped up, not redone.** The next `curria ingest` computes only the missing MuQ embeddings and reports the cost first: about 45 minutes for 1,011 tracks on an M4.
- **BREAKING: existing trained models are refused** until `curria train` is run again, because the classifier's input has changed.
- **BREAKING: ingest, training and classification need the MuQ model file** (896 MB). No ready-made ONNX export exists, so the repo gains a script that produces it.

This does **not** make LYRICAL ready for automatic tagging. Of the 80 tracks the new model is most confident are LYRICAL, about half are. LYRICAL is also expected to keep failing the readiness bar, because separability is still measured on CLAP (0.21 against a floor of 0.50). Changing that bar is out of scope.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `audio-ingestion`: ingest also produces a tagging embedding per track, tracks its version separately from CLAP's, and computes only whichever embedding is missing
- `taxonomy-training`: the classifier input becomes both embeddings plus computed features
- `track-classification`: classification uses both embeddings, and reports tracks it skipped for lacking one

## Impact

- **Code:** `src/embedding` (new encoder, ingest, repository), `src/modeling` (feature vector, layout, model loading, attribution), `src/infra/migrations.rs`, the `ingest`, `train` and `classify` commands, and the `examples/` harnesses that build feature vectors.
- **Database:** one new table. Nothing existing is altered or recomputed.
- **Dependencies:** ONNX Runtime's CoreML support is compiled in on macOS. CLAP stays on the CPU, where it measured faster.
- **Disk and memory:** 896 MB for the model, roughly 4 MB of embeddings per 1,000 tracks, and one extra model in memory during ingest.
- **Licence:** MuQ's weights are CC-BY-NC 4.0, which suits a personal, free tool. The weights are not committed to the repo.
- **In-flight work:** `add-gpui-desktop-app` runs ingest, train and classify through the same library calls. Their signatures stay compatible, so the app needs no change beyond showing the new messages.
