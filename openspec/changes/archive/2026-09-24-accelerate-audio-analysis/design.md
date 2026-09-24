## Context

Ingest is the only expensive operation in the tool: 8,152 CLAP passes over the 1011-track library, 0.77 s per track, ~14 minutes end to end. Two prior attempts to accelerate it via hardware both failed on measurement:

- CoreML on the CLAP encoder: **1.65x slower** on inference alone (43.5 ms/chunk vs 26.3 ms), and `MLProgram` would not compile the HTSAT export at all. Left behind a feature flag, off by default.
- The `Metal`/`CUDA` device selection that `openspec/specs/audio-ingestion/spec.md:52-57` still promises only ever drove the 512→4 classifier head — microseconds of work. It never touched ingest cost.

Stage profiling (`examples/profile_ingest.rs`, 20 tracks / 142 chunks) gives the real breakdown per chunk:

| phase | cost | share |
|---|---|---|
| hash | 1.5 ms | 2% |
| decode + resample | 33.1 ms | 38% |
| mel | 21.5 ms | 25% |
| inference | 30.6 ms | 35% |

Whole-run CPU accounting was 34.69 s CPU against 16.75 s wall — **2.07x average parallelism on 10 cores** (4 performance + 6 efficiency). Inference is already internally parallel via ONNX Runtime's intra-op pool; decode and mel are strictly single-threaded.

The constraint that shapes this design: chunk placement and the mel front-end are covered by `ANALYZER_VERSION`, whose documented rule is that any change to chunk placement, mel front-end, or encoder forces a version increment and a full re-ingest. The user has accepted a version bump for this change (beta project), which unlocks the two largest wins but means everything output-changing should land together so the re-ingest is paid once.

## Goals / Non-Goals

**Goals:**

- Cut per-chunk ingest cost substantially, targeting the inference floor of ~35 ms/chunk (from 86.7 ms).
- Eliminate resampling aliasing, which is a quality defect in every currently stored embedding.
- Stop decoding audio that is never embedded; bring peak RSS down from 1.19 GB toward the ~30 MB the work actually requires.
- Keep the mel front-end **bit-identical** so that any measured accuracy movement is attributable solely to the deliberate audio-path changes.
- Leave `openspec/specs/audio-ingestion/spec.md` describing behaviour that is actually true.

**Non-Goals:**

- Pipelining decode/mel against inference. It was the original motivation and measurement demoted it: average parallelism is already 2.07x, inference is internally 5-6x parallel, and its ceiling shrinks as everything here lands. Revisit against fresh numbers afterwards.
- Any further GPU/NPU work. Two measured failures is enough evidence to stop until a CLAP export built for CoreML exists.
- Changing the encoder, the chunk-count formula `clamp(floor(d/45), 4, 16)`, or the 5%–95% span. Chunk *offsets* shift only as a consequence of the duration-source change, not by redesign.
- Re-tuning the dedup similarity threshold, even though embeddings change. Section 8 of the previous change measured the shift at one group out of 46.

## Decisions

### D1. Sparse, contiguous mel filterbank — bit-identical by construction

Replace `Vec<[f64; N_MELS]>` indexed `[bin][mel]` with one entry per mel filter holding `start_bin` and a contiguous `Vec<f64>` of weights over that filter's live bin range.

The projection loop then iterates a mel's own weights contiguously, over ~10-30 bins instead of 513, and never touches the ~213 bins above 14 kHz that are zero for every filter.

**This cannot change the output.** The current loop already guards `if w != 0.0` before accumulating (`src/mel.rs:166`), so zero-weight terms contribute nothing today. Iterating only the non-zero range preserves both the set of added terms and their order — and floating-point addition is order-sensitive but not set-insensitive, so identical order plus identical terms gives identical bits.

*Alternative considered:* transpose to a dense `[mel][bin]`. Simpler, fixes the stride, but still scans 513 bins per mel including the dead upper range. Sparse costs little more and removes the waste entirely.

### D2. Keep the complex FFT — deliberately declining a real-FFT speedup

`log_mel` runs a full complex FFT on a buffer whose imaginary part is always zero (`src/mel.rs:151-153`). A real-to-complex transform would be roughly 2x faster on that step.

**Rejected for this change.** A real FFT produces different low-order bits, which would make the mel front-end non-bit-identical and destroy the attribution property D1 buys: we would no longer be able to say that any accuracy movement came from the decode/resample changes. The speedup remains available as a separate, independently-measurable change.

### D3. Chunk offsets derive from container-reported duration

Seek-and-decode requires knowing the duration *before* decoding. Today it comes from `samples.len()` after a full decode (`src/audio.rs:222`).

Switch to the container's `num_frames` / `sample_rate`. When a container does not report `num_frames`, fall back to the current full-decode path for that track, preserving correctness at the old cost.

This is known to shift some offsets: the previous change measured two library tracks tagged 315.011 s and 450.011 s whose decoded length came out fractionally lower, changing `floor(d/45)` from 7→6 and 10→9. Under this decision they keep the higher count. That is a deliberate, documented consequence, and is part of why the version increments.

*Alternative considered:* keep the decoded length as the source of truth. That requires decoding the whole file, which is exactly the cost being removed.

### D4. Correctness comes from trimming, not from seek precision

The obvious risk with seeking is that `SeekMode::Coarse` on VBR MP3 without a seek index lands *after* the requested position by an unspecified amount, which would make chunk placement depend on `symphonia`'s internals.

Design around it rather than trusting it: **seek to slightly before the target, then decode forward and trim to the exact requested sample index.** `SeekedTo` reports where the seek actually landed, so the number of samples to discard is computable. Seek becomes purely an optimisation for how much decoding is skipped; the sample range that reaches the resampler is exact and independent of seek precision.

This yields a strong test: a seek-decoded window must be **bit-identical** to the corresponding slice of a full decode.

### D5. Band-limited resampling with fixed, documented parameters

Replace linear interpolation with a polyphase/sinc resampler (`rubato`). Resampler quality parameters affect the output and therefore the embeddings, so they must be pinned in code as named constants with the analyzer-version rule applying to them, not left at library defaults that could shift on a dependency bump.

### D6. Resample a padded window, then trim — so a chunk does not depend on where it sits

A band-limited resampler has filter state. Resampling an isolated 10 s window is not equivalent to slicing a fully-resampled track: the filter starts cold at the window edge.

Therefore: decode the 10 s window **plus a fixed context margin on each side** at the source rate, resample the padded span, then trim to exactly `CHUNK_DURATION_SECS × 48000` samples. The margin must exceed the resampler's filter length so the retained region is fully warmed up.

Order of operations per chunk:

```
  seek(offset - margin)
        │
        ▼
  decode forward, mono-mix          ← at source rate
        │
        ▼
  trim to exact sample range        ← D4: exactness lives here
        │
        ▼
  band-limited resample to 48 kHz   ← D5
        │
        ▼
  trim to exactly 480,000 samples   ← D6: discard warm-up margin
```

*Alternative considered:* resample the whole file once, then slice. Bit-identical to today's slicing semantics but reintroduces the full-file cost this change exists to remove.

### D7. Per-chunk mel in parallel

Each chunk's mel is independent, so `MelExtractor::log_mel` can run across a track's 4-16 chunks concurrently. `MelExtractor` holds only read-only state plus `Arc<dyn rustfft::Fft<f32>>`, which is `Send + Sync`, so no interior mutability is involved. Results are collected in chunk order, so output is deterministic and unaffected.

The per-frame scratch buffers currently hoisted out of the frame loop (`src/mel.rs:144-145`) become per-task rather than per-call.

### D8. ONNX thread count set by measurement

`with_intra_threads(available_parallelism)` hands ORT all 10 cores including 6 efficiency cores (`src/embeddings.rs:129-134`). Compute-bound work often loses from this, because performance cores wait at each sync point.

The value will be **chosen by measurement across candidates** (4, 6, 8, 10), not reasoned into place. Whatever wins is pinned with the measured table in a comment, following the precedent set by the CoreML investigation.

### D9. One version bump for all output-changing work

`ANALYZER_VERSION` goes 2 → 3 exactly once, after D3–D6 have all landed. Bit-identical work (D1, D2, D7) does not require it but ships alongside. The existing skip logic recomputes stale rows without a flag and the ingest banner already reports the one-time cost, so no new migration machinery is needed.

### D10. Acceptance is per-phase, so the audio change is isolated

| what | test | expectation |
|---|---|---|
| D1, D7 | mel output vs a fixture captured from the current implementation | **bit-identical** |
| D4 | seek-decoded window vs the same range from a full decode | **bit-identical** |
| D5 | resample a 20 kHz tone 96 kHz → 48 kHz | alias energy far below the linear-interpolation baseline |
| D6 | a chunk's samples vs the same audio at a different offset in a longer file | identical |
| whole | held-out accuracy, format gap | compared against 80.2% / 11.2 pp |

## Risks / Trade-offs

- **Seek lands after the target on VBR MP3 without an index** → D4 removes the dependency entirely by seeking early and trimming to an exact sample index; a bit-identical test against full decode enforces it.
- **A container reports no duration** → fall back to the full-decode path for that track. Slower for those files, never wrong.
- **Chunk counts change for tracks whose tagged and decoded durations straddle a 45 s multiple** → accepted and documented; it is one cause of the version bump. Known to affect 2 of 1011 tracks.
- **Per-chunk decoder setup could exceed the decode it saves on short tracks.** A 3-minute track needs 4 chunks; if probe + decoder construction costs more than decoding 180 s, seek-and-decode is a net loss there. Mitigation: measure setup cost first (Open Question 1) and, if material, apply seek-and-decode only above a measured duration threshold, keeping full decode below it.
- **Accuracy will move**, because the audio reaching the encoder genuinely changes — better resampling should help, shifted offsets are neutral. The risk is misreading a small movement as a regression; D10 pins the comparison to the recorded 80.2% / 11.2 pp on the stored split with fixed hyperparameters.
- **Two new dependencies** (`rubato`, `rayon`) on a tool that currently builds with neither. Both are widely used and neither is exotic; `rayon` could be avoided with std threads if the dependency is unwelcome.
- **A re-ingest is mandatory** and takes ~14 minutes today (less afterwards). The database should be backed up first; the existing banner says so.

## Migration Plan

1. Land D1, D2, D7, D8 — no version change, mel proven bit-identical, so the library keeps working untouched.
2. Land D3–D6 behind the version bump to 3.
3. `curria ingest` recomputes all 8,152 chunk embeddings automatically (no flag), resumably, with the cost banner shown first.
4. `curria train` — the analyzer-version check already refuses stale models, so retraining is forced rather than optional.
5. Compare against the recorded baseline and record the measured figures in `tasks.md`, as the previous change did.

**Rollback:** restore the database backup and check out the previous commit. There is no forward-compatible path for version-3 embeddings on an older build, which is why the banner recommends the backup.

## Open Questions

1. **What does per-chunk decoder setup actually cost?** This decides whether seek-and-decode needs a short-track fallback (D4 risk above). Worth a spike before committing to the approach.
2. **Which `rubato` quality profile?** There is a real trade-off between resampler cost and stopband attenuation, and the choice is baked into the analyzer version — so it wants measuring on both axes, not picking by reputation.
3. **Does the 16-chunk cap deserve revisiting here?** Section 8 measured the >900 s bucket at 12.3% observed audio against ~21% everywhere else. Cheaper decoding makes a higher cap more affordable, but it changes chunk placement, so if it is ever going to happen, doing it inside this version bump avoids a third one. Currently out of scope.
4. **Is the file hash worth keeping in the ingest path?** It re-reads every file in full for 1.5 ms/chunk. Cheap, but redundant if import already hashed the file.
