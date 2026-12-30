# Design

## Context

See proposal.md for motivation. Every song has 4 to 16 windows of 10 seconds. Each window goes through CLAP (`embedding/encoder.rs`, CPU) and MuQ (`embedding/muq.rs`, CoreML). CLAP's vectors are stored per window and as a mean, under `embedding::VERSION`; MuQ's only as a mean, under `MUQ_VERSION`.

What rests on CLAP's vectors besides search: sound tags, tag suggestions, separability (its floor of 0.50), next-song fits, half or double tempo, and matching a returning song (likeness of at least 0.99).

Most readers of these vectors do not check their version. MuQ-MuLan's matching vector has CLAP's width, 512, so mixing the two would give wrong rankings without an error.

The project has no users, so it is designed as if CLAP and MuQ had never been there: no code handles data from before the change.

### What the trial measured

On 2026-12-30, on 1,000 songs (8,056 windows), 905 of them rated, with `OpenMuQ/MuQ-MuLan-large` at revision `2e01c796b71dca71b45251384c04cd7b237c9020` in PyTorch. Average precision over 31 paired splits, with production training settings:

| Classifier input | FLOWING | LYRICAL | STACATO | STILL |
|---|---|---|---|---|
| CLAP + MuQ (today) | 93.1 | 51.3 | 95.3 | 95.6 |
| **MuQ-MuLan, matching + middle layers** | **94.9** | **57.4** | **96.4** | **94.8** |
| MuQ-MuLan matching + MuQ | 94.2 | 56.0 | 96.4 | 95.4 |
| MuQ-MuLan matching alone | 94.8 | 51.7 | 96.3 | 95.0 |
| CLAP + MuQ-MuLan's middle layers | 93.8 | 53.2 | 95.8 | 95.4 |

Share of a song's 10 nearest songs, copies left out, that have its tag:

| Vector | FLOWING | LYRICAL | STACATO | STILL |
|---|---|---|---|---|
| CLAP | 0.873 | 0.192 | 0.655 | 0.648 |
| **MuQ-MuLan matching** | 0.855 | 0.192 | **0.766** | **0.740** |
| MuQ-MuLan middle layers | 0.845 | 0.170 | 0.705 | 0.568 |

- **Speed:** 0.53 s a window on an M4's CPU for the whole audio half; 74 minutes for the library. Layers 0 to 8 on the GPU took 0.21 s a window and agreed with the CPU to a cosine of 0.9999999. A text took 0.025 s.
- **Size:** 663M parameters: 334M audio, 328M text.
- **Search:** in a blind test of 17 searches the user preferred MuQ-MuLan for 5 and CLAP for 3, with 9 ties, mostly good on both sides.

### What the gate measured

On 2026-12-30, on a 10-core M4 with 16 GB, with the files of `scripts/export_muq_mulan.py` run in Rust by a temporary example (`examples/listening_speed.rs` is what stays of it). Times are over the same 20 songs of the library (155 windows, after a first song left out of the average).

| Encoder | Runs on | Per window |
|---|---|---|
| CLAP, today | CPU | 0.028 s |
| MuQ, today | Neural Engine | 0.106 s |
| **CLAP and MuQ together, today** | | **0.134 s** |
| **MuQ-MuLan, both vectors** | **Neural Engine** | **0.130 to 0.140 s** |
| MuQ-MuLan, both vectors | CPU | 0.658 s |
| MuQ, today | CPU | 0.596 s |

- **Agreement with PyTorch,** lowest cosine: matching 0.9999997 and tagging 0.9999992, on a window from each of 20 songs; text 0.9999999, on 56 searches, names and accented words.
- **Agreement of the Neural Engine with the CPU,** lowest cosine over all windows of the 20 songs: matching 0.999979, tagging 0.999984.
- **Trimming:** 114,871 of 250,002 word pieces are kept, and all 56 texts are split alike. So are 2,781 of 2,783 names in the library; the other two contain a Cyrillic "Д".
- **Loading:** the audio half takes 13 s the first time, while CoreML compiles it, and 2 s after. The text half takes under 1 s, and a text 0.011 s.
- **Memory:** the audio half holds 1.2 GB on the Neural Engine and 2.0 GB on the CPU, with peaks of 1.8 to 2.5 GB that include the 20 songs' decoded audio. The text half holds 1.3 to 1.8 GB, against 0.84 GB for CLAP's.
- **Download:** 2.19 GB (`encoder.onnx` 1,270 MB, `text.onnx` 898 MB, `log_mel.onnx` 17 MB, `tokenizer.json` 4 MB), against 1.52 GB today. CoreML's compiled copy takes 2.4 GB more on disk.

**Decision, 2026-12-30:** the user saw these numbers and chose to go on, with ONNX and the Latin-script word list. Candle was not needed. Trimming further was measured and turned down: leaving out accented letters would save 92 MB more but misread 94 of 2,512 names in the library, and keeping only an English dictionary's pieces would save about 275 MB but split words such as "reggaeton" differently.

### What the finished app measured

On 2026-12-30, on a copy of the library, with vectors made by the app's own ingest. "Before" is CLAP and MuQ, on the same songs, ratings and splits.

- **Listening to the library:** 1,000 songs (8,056 windows) in 1,060 s, about a second a song as before, with two workers on the Neural Engine and other work running at times. No song failed.
- **Tagging,** average precision over 31 paired splits, 905 rated songs:

| | FLOWING | LYRICAL | STACATO | STILL |
|---|---|---|---|---|
| Before | 93.1 | 51.3 | 95.3 | 95.6 |
| Now | 94.9 | 58.3 | 96.3 | 94.6 |
| Change | +1.81 | +6.98 | +1.08 | -0.98 |
| Splits it is higher on | 31 | 28 | 24 | 9 |

  STILL is just inside the limit of 1 point. LYRICAL ranks better, but at the default cut-off its precision fell from 89.5 to 83.9 with the same recall. The top tag is right for 95.8% of songs, against 96.1%.
- **Similar songs,** share of the 10 nearest that have the tag: FLOWING 0.872 to 0.855, LYRICAL 0.192 to 0.189, STACATO 0.656 to 0.763, STILL 0.648 to 0.741.
- **Same-song likeness stays 0.99.** Copies: the library's two pairs 0.9994 and 1.0000; six songs as WAV 0.9989 or more, as 256 kbps AAC 0.9997 or more. Instrumental against vocal versions, three pairs: 0.9819, 0.9427 and 0.9388. As with CLAP, low-bitrate copies fail and are reported as unclear: 128 kbps AAC 0.83 to 0.96, 96 kbps 0.77 to 0.93.
- **The separability floor stays 0.50.** The scores rose a little and the same tags pass: FLOWING 0.571 to 0.599, STACATO 0.619 to 0.688, STILL 0.557 to 0.594; LYRICAL still fails, 0.296 to 0.308.
- **Tempo:** sure tempos agree with file BPMs for 128 of 133 songs (96.2%), against 125 of 131 (95.4%).
- **Sound tag thresholds:** each of the 29 was set to give about as many songs as before. The user accepted them as suggested on 2026-12-30, without listening to each, because sound tags are to be removed in a later change. "strings", "cello" and "reverb-heavy" hardly tell songs apart.
- **Averages kept apart** instead of one per song, on the same splits, each block scaled so the whole keeps its length. Change in average precision:

| | FLOWING | LYRICAL | STACATO | STILL |
|---|---|---|---|---|
| Middle half and edges | +0.12 | -0.44 | -0.16 | -0.22 |
| Calmer and more intense half | +0.05 | +0.65 | +0.12 | -0.29 |

  LYRICAL is higher on 14 and 17 of 31 splits, no clear gain, so neither is adopted.

## Goals / Non-Goals

**Goals:**
- One audio pass per window, one version and one download.
- No trace of CLAP or MuQ in the code or the tables.

**Non-Goals:**
- Upgrading old data.
- Better search.
- New sound tags, or different windows. Earlier tests of twice as many windows, and of windows around the middle, both lowered accuracy.
- Intensity curves as classifier input. Measured on the same splits, they did not help: LYRICAL fell from 51.3 to 45.6 with the whole curve at full scale, and no version beat today's input.

## Decisions

**Both vectors come from one pass.**
- *Matching:* the model's own audio vector, 512 wide, scaled to unit length per window. A song's is the mean over its windows, scaled again.
- *Tagging:* hidden states 4 to 8 of the MuQ inside MuQ-MuLan, averaged over time and layers, 1024 wide. A song's is the mean over its windows, scaled to unit length. These are the layers used from MuQ today, fixed before any scores were seen.

The inner MuQ was trained further, so it is not the MuQ in use: their vectors for ten songs had cosines of 0.52 to 0.69. Stored MuQ vectors cannot be reused. Keeping plain MuQ beside MuQ-MuLan was no better, and needs a second model.

**ONNX first, Candle as the fallback.** The front end has the same statistics as MuQ's, and the encoder is the same design, which already runs through `ort` and CoreML. The export makes three files: `log_mel.onnx` (CPU, as its power spectrum overflows 16-bit floats), `encoder.onnx` with both outputs, and `text.onnx`. Candle, already a dependency, could read the original weights and let `ort` go, but the encoder would have to be written by hand. It is tried only if ONNX is too slow or disagrees with PyTorch.

**A gate before anything else changes.** The exported model must agree with PyTorch to a cosine of at least 0.9999, and its speed is measured in Rust beside CLAP and MuQ on the same songs. The user decides from those numbers whether to go on.

**Trim the text half's word list, and prove it.** About 192M of the text half's parameters are the embeddings of some 250,000 word pieces. The export keeps the special pieces and every piece made of Latin letters, digits, punctuation and symbols, and renumbers the tokenizer. Kept rows are unchanged, so any text split into the same pieces gives the same vector. The export compares both on a list of searches, artist names and accented words. If any differs, the full list ships.

**Text and audio load separately.** Search holds only the text half in memory; an update holds only the audio half and frees it when done.

**One migration recreates the tables, empty.** `embeddings` and `track_embeddings` come back with a `tagging` column, `sound_term_embeddings` and the recorded sound tag members are emptied, and `muq_track_embeddings` goes. No old vector is then left to be compared with a new one, and no reader has to check versions. `embedding::VERSION` becomes 5 and `MUQ_VERSION` goes. Per-window tagging vectors add about 33 MB per 1,000 songs.

**Thresholds are suggested, then set by ear.** `vet_sound_terms` suggests for each term the threshold that gives it as many songs as today, and lists the songs on both sides of it. The user confirms or moves each.

**Other numbers tuned to CLAP are measured again.** These are the separability floor, the same-song likeness, and the tempo check's agreement with file BPMs. Each is recorded here with its measurement.

## Risks / Trade-offs

- [CoreML gives wrong or no output, as newer ONNX Runtime versions did for MuQ] → `ort` stays pinned; the gate compares outputs; Candle is the fallback.
- [Everything rests on one model] → Accepted.
- [STILL and FLOWING lose a little: STILL 0.8 points in tagging, FLOWING 0.018 among similar songs] → Accepted for the larger gains elsewhere.
- [LYRICAL has 83 rated songs, so its gain is uncertain] → The comparison is repeated on vectors made by the app before the change is finished.
- [Search depends on wording: "organic" and "A organic track" shared no top-ten songs] → Queries are encoded as typed, as in the blind test.
- [The text half needs memory while search is in use] → Trimming; memory is measured at the gate.
- [The weights are non-commercial] → Accepted: Curria is personal and free.
