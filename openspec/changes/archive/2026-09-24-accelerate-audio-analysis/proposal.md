## Why

Ingest costs 86.7 ms per chunk (0.77 s per track, ~14 minutes for the 1011-track library), and profiling shows most of that is waste rather than work:

- **The mel projection scans zeros against the grain of its own memory layout.** `mel_filterbank()` stores `[bin][mel]` (`src/mel.rs:84-93`) while the hot loop holds `mel_idx` fixed and walks `bin` (`src/mel.rs:162-169`) — a 512-byte stride. Of 32,832 iterations per frame, roughly 600 do useful work; the rest scan a filterbank that is zero above ~300 bins. That is ~33M strided loads and branches per chunk, next to an FFT costing ~10 MFLOP.
- **We decode and resample 100% of every file to use 20.7% of it.** `load_audio` decodes the whole track (`src/audio.rs:140-178`) and `resample` interpolates the whole track (`src/audio.rs:188-207`) before `extract_chunks` discards ~79% (`src/audio.rs:214-236`). Peak RSS measured 1.19 GB where the genuine need is ~30 MB.
- **Resampling has no anti-aliasing filter.** `resample` is bare linear interpolation, so downsampling 44.1/96 kHz material folds high-frequency content back into the audible band. That aliasing is fed directly to CLAP, making it a quality defect in every embedding currently stored, not only a performance issue.
- **ONNX Runtime is given all 10 cores including the 6 efficiency cores** (`src/embeddings.rs:129-134`), which on Apple Silicon commonly loses to using performance cores only.

A prior attempt to solve this with GPU acceleration failed on measurement: CoreML was 1.65x slower on inference alone. The remaining wins are all on the CPU path, and the largest of them do not change what is computed.

## What Changes

- Restructure the mel filterbank to a contiguous, sparse-aware representation. **Output must remain bit-identical** — the existing `if w != 0.0` guard already excludes zero terms, so the surviving additions and their order do not change.
- Remove per-sample bounds-checked gathers and per-chunk reallocation from the mel front-end (`src/mel.rs:136`, `src/mel.rs:150`, `src/commands/ingest.rs:187`). Also bit-identical.
- Compute each chunk's mel spectrogram in parallel across a track's chunks.
- **BREAKING** Decode only the windows that get embedded: seek to each chunk offset and decode ~10 s instead of the entire file. Chunk offsets become a function of the container-reported duration rather than the decoded sample count.
- **BREAKING** Replace linear-interpolation resampling with a band-limited resampler, eliminating aliasing.
- **BREAKING** Increment `ANALYZER_VERSION` to 3. The two changes above alter the audio reaching the encoder, so every stored embedding must be recomputed. The existing version-skip machinery already handles this without a flag.
- Set ONNX Runtime's intra-op thread count from measurement rather than from `available_parallelism`.
- Correct the stale GPU acceleration requirement, which promises Metal and "significantly faster than CPU" — both measured false.

Explicitly **not** included: pipelining decode/mel against inference. It was the original motivation, but measurement demoted it — average parallelism is already 2.07x and inference is internally 5-6x parallel, so its ceiling shrinks as the above lands. It can be reconsidered afterwards against fresh numbers.

## Capabilities

### New Capabilities

None. This change alters how an existing capability performs its work.

### Modified Capabilities

- `audio-ingestion`: chunk extraction becomes a seek-and-decode operation over container-reported duration rather than a slice of a fully decoded track; resampling must be band-limited; the analyzer version rule gains a third version; the GPU acceleration requirement is replaced with one that reflects measured behaviour.

## Impact

**Code**
- `src/mel.rs` — filterbank layout, projection loop, padding and allocation
- `src/audio.rs` — seek-based chunk extraction, band-limited resampling, duration source
- `src/embeddings.rs` — ONNX thread count, mel invocation across chunks
- `src/analyzer.rs` — `ANALYZER_VERSION` 2 → 3
- `src/commands/ingest.rs` — avoid cloning chunk samples

**Dependencies**
- Add a resampling crate (`rubato`, or an equivalent polyphase/sinc implementation)
- Add `rayon` for per-chunk mel parallelism

**Data**
- All 8,152 stored chunk embeddings and 1011 track-level embeddings are invalidated and recomputed on the next `curria ingest`. Trained models must be retrained, which the existing analyzer-version check already enforces.

**Specs**
- `openspec/specs/audio-ingestion/spec.md:52-57` is factually wrong today and is corrected here.

**Risks**
- `SeekMode::Coarse` on VBR MP3 without a seek index can land after the requested position by an unspecified amount, which would break the determinism guarantee the spec carries. Seek precision must be chosen and tested, not assumed.
- Container-reported duration and decoded duration are known to disagree (two tracks in the library tagged 315.011 s and 450.011 s decoded fractionally shorter, changing their chunk count). The duration source must be specified exactly.
- Accuracy is expected to move, since the audio reaching the encoder genuinely changes. The recorded 80.2% held-out / 11.2 pp format gap is the comparison baseline.
