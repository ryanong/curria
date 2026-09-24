## 1. Baseline and Spikes (before changing behaviour)

- [x] 1.1 Extend `examples/profile_ingest.rs` to report per-phase CPU time alongside wall time, so average parallelism per phase is visible rather than inferred from the whole run
- [x] 1.2 Capture the current mel output for a fixed synthetic waveform as a committed test fixture (synthetic only — no library audio), to serve as the bit-identity reference for sections 2 and 3
- [x] 1.3 Record the current baseline in this file: 86.7 ms/chunk, 0.77 s/track, phase split, 2.07x average parallelism, 1.19 GB peak RSS
- [x] 1.4 **Spike (design Open Question 1):** measure probe + decoder construction cost per file, and compare `n_chunks × (setup + 10s decode)` against one full decode for 3-minute, 7-minute and 70-minute tracks; record whether a short-track fallback threshold is needed
- [x] 1.5 **Spike (design Open Question 2):** measure candidate `rubato` quality profiles on both cost and stopband attenuation; pick one and record the numbers behind the choice

### 1.2 The mel fixture

`tests/fixtures/mel_reference.f32`: 101 frames × 64 mels of raw little-endian
`f32`, captured from the current implementation for a 1 s synthetic waveform
defined in `src/mel.rs` (`fixture::waveform`). The waveform is built entirely
from integer arithmetic and power-of-two divisions — no library audio, and no
platform-dependent `sin` — across four regions: tonal, broadband, digital
silence, and the two summed. `src/mel.rs::log_mel_matches_committed_fixture`
compares raw bits, and `CURRIA_BLESS_MEL=1` regenerates it.

### 1.3 Baseline

Carried forward from the measurement recorded in `design.md` (20 tracks /
142 chunks, 10-core Apple Silicon); not re-measured here, because it is the
pre-change state of a library this machine does not hold.

| phase | cost/chunk | share |
|---|---|---|
| hash | 1.5 ms | 2% |
| decode + resample | 33.1 ms | 38% |
| mel | 21.5 ms | 25% |
| inference | 30.6 ms | 35% |
| **total** | **86.7 ms** | |

0.77 s/track, 34.69 s CPU against 16.75 s wall = **2.07x** average
parallelism, **1.19 GB** peak RSS, 8,152 chunks over 1011 tracks.

### 1.4 Windowed decoding is a win everywhere — no fallback threshold needed

`examples/spike_decode_cost.rs`, against a synthetic corpus generated with
`ffmpeg` (pink noise + a 440 Hz tone, 44.1 kHz stereo, transcoded to each
format). Minimum of 3 runs.

| file | dur | n | setup | full decode | 1 window | fresh×n | shared | speedup |
|---|---|---|---|---|---|---|---|---|
| t180.mp3 | 180 s | 4 | 0.1 ms | 79.4 ms | 4.2 ms | 17.4 ms | 16.9 ms | **4.69x** |
| t180_noxing.mp3 | 168 s | 4 | 0.1 ms | 78.5 ms | 4.2 ms | 17.4 ms | 17.2 ms | **4.58x** |
| t180.m4a | 180 s | 4 | 0.2 ms | 79.3 ms | 4.2 ms | 17.7 ms | 16.9 ms | **4.68x** |
| t180.flac | 180 s | 4 | 0.1 ms | 51.8 ms | 2.8 ms | 11.3 ms | 11.2 ms | **4.64x** |
| t420.mp3 | 420 s | 9 | 0.1 ms | 184.8 ms | 4.3 ms | 39.1 ms | 38.5 ms | **4.80x** |
| t420.m4a | 420 s | 9 | 0.2 ms | 185.7 ms | 4.3 ms | 40.1 ms | 38.6 ms | **4.82x** |
| t420.flac | 420 s | 9 | 0.1 ms | 118.7 ms | 2.8 ms | 25.5 ms | 25.0 ms | **4.74x** |
| t4200.mp3 | 4200 s | 16 | 0.1 ms | 1852.6 ms | 4.2 ms | 69.9 ms | 68.8 ms | **26.94x** |
| t4200.m4a | 4200 s | 16 | 0.6 ms | 1812.8 ms | 4.2 ms | 76.4 ms | 66.8 ms | **27.16x** |
| t4200.flac | 4200 s | 16 | 0.1 ms | 1192.6 ms | 2.7 ms | 45.7 ms | 53.9 ms | **22.11x** |

**No short-track fallback threshold is needed** (so task 5.6 records why
rather than implementing one). The risk the design raised was that probe +
decoder construction might exceed the decode it saves on a 3-minute track.
Setup measures **0.1–0.6 ms** — three orders of magnitude below a full decode,
and small even against a single 10 s window. The worst case in the table is
3-minute FLAC, which is still **4.6x** faster windowed.

Two findings worth carrying forward:

- **`fresh×n` ≈ `shared`.** Because setup is so cheap, reopening the file per
  window costs essentially the same as seeking a shared reader. The choice can
  be made on clarity rather than speed.
- **MP3 without a Xing header reports the wrong duration.** `t180_noxing.mp3`
  is 180 s of audio but the container reports **168 s**, a 6.7% error, because
  symphonia has to estimate from bitrate. Under D3 that shifts chunk
  placement (a 5%–95% span of 168 s rather than 180 s). It stays inside the
  real audio so nothing breaks, but it is a second, previously unrecorded
  cause of offset movement, beyond the two tracks named in `design.md`.

### 1.5 Resampler profile: `Fft`, pinned to BlackmanHarris2 / 256-frame sub-chunks

`examples/spike_resampler_quality.rs`. The headline probe is a 40 kHz tone at
96 kHz: downsampling to 48 kHz mirrors it to **8 kHz**, which is inside CLAP's
50 Hz–14 kHz mel range. That is the aliasing that actually reaches the
encoder. Minimum of 5 runs for cost.

| profile | 8 kHz fold | 23.5 kHz fold | 14 kHz passband | 10 s @96k | 10 s @44.1k |
|---|---|---|---|---|---|
| linear (current) | **−0.6 dB** | −0.6 dB | −3.61 dB | 0.52 ms | 0.45 ms |
| poly cubic | −0.6 dB | −0.6 dB | −2.17 dB | 1.27 ms | 1.21 ms |
| **fft, 256-frame sub-chunks** | **−159.7 dB** | −173.2 dB | −0.63 dB | **2.87 ms** | **3.11 ms** |
| fft, 1 sub-chunk | −158.6 dB | −177.0 dB | −0.63 dB | 2.72 ms | 3.68 ms |
| sinc 64, bh2 | −149.5 dB | −44.2 dB | −0.63 dB | 9.31 ms | 11.96 ms |
| sinc 128, bh2 | −143.8 dB | −50.2 dB | −0.63 dB | 18.06 ms | 20.29 ms |
| sinc 256, bh2 | −157.9 dB | −64.9 dB | −0.63 dB | 30.41 ms | 48.52 ms |
| sinc 256, blackman2 | −142.9 dB | −59.1 dB | −0.63 dB | 30.65 ms | 48.64 ms |

**The defect is confirmed and it is severe.** Linear interpolation passes a
40 kHz tone into the mel band at −0.6 dB — essentially full scale. Every
96 kHz track in the library has been embedded with its ultrasonic content
folded on top of its music.

**`Fft` is chosen**, because it wins on both axes rather than trading between
them: best-in-class in-band rejection (−159.7 dB, ~160 dB better than
today), the flattest passband, the best near-Nyquist behaviour, and 3–17x
cheaper than any sinc profile. At ~3 ms per chunk it is under 10% of the
33.1 ms the decode+resample phase costs today.

`poly cubic` is recorded as the negative result it is: it has no
anti-aliasing filter at all, so it measures identically to linear on the probe
that matters while costing 2.5x more.

Per the spec's "resampler settings are pinned" requirement, the choice is
written as explicit `Fft::new_custom` arguments rather than `Fft::new`'s
defaults, so a rubato upgrade cannot silently change what the encoder sees.

## 2. Mel Front-End — Bit-Identical Optimisations

- [x] 2.1 Add a test asserting `MelExtractor::log_mel` matches the 1.2 fixture exactly, and confirm it passes before any optimisation
- [x] 2.2 Replace the `Vec<[f64; N_MELS]>` filterbank with a per-filter sparse representation holding `start_bin` and a contiguous weight slice covering only that filter's live bin range
- [x] 2.3 Rewrite the projection loop to iterate each filter's own weights contiguously, preserving the existing increasing-bin summation order exactly
- [x] 2.4 Confirm the 2.1 bit-identity test still passes, and add a unit test asserting the sparse filterbank sums to the same per-bin totals as the dense one
- [x] 2.5 Remove the per-sample bounds-checked gather in the frame loop (`src/mel.rs:150`) in favour of slice-based windowing, given `num_frames` already guarantees the range
- [x] 2.6 Avoid the per-call `reflect_pad` allocation (`src/mel.rs:136`) and the per-chunk sample clone in ingest (`src/commands/ingest.rs:187`)
- [x] 2.7 Re-measure mel cost per chunk against the 1.3 baseline and record the figure
- [x] 2.8 Confirm 2.1 still passes after all of section 2 — no `ANALYZER_VERSION` change may be required by any task in this section

### 2.7 Mel front-end: 20.76 ms → 1.87 ms per chunk (11.1x)

One 10 s chunk (480,000 samples at 48 kHz, 1001 frames), minimum of 20 runs
after 3 warm-up runs, release build, same machine as the 1.3 baseline. The
pre-change implementation was measured by compiling `HEAD:src/mel.rs`
alongside the new one, so both numbers come from the same run of the same
binary rather than from two different builds.

| | per chunk (min) | per chunk (mean) |
|---|---|---|
| before | 20.76 ms | 21.17 ms |
| after | **1.87 ms** | 2.37 ms |

The 20.76 ms measured here lands within 4% of the 21.5 ms the 1.3 baseline
recorded on the real library, which is the cross-check that this synthetic
chunk is representative: mel cost depends only on the sample count, which is
fixed at 480,000 per chunk.

What the saving is: the dense bank held 513 × 64 = **32,832** weights, of
which only **577** are non-zero, and the projection multiplied through all of
them with a 512-byte stride between successive bins of the same filter. The
sparse bank stores exactly those 577, contiguously per filter. No filter
reaches past bin 298, so **42%** of the power spectrum is no longer computed
at all.

**Bit-identity holds.** The committed 1 s fixture matches, and a direct
old-vs-new comparison over a full 10 s chunk — 64,064 values — found **0**
differing bits. `ANALYZER_VERSION` therefore does not move, as this section
requires. Preserving the summation order is what buys this: each filter's
weights are visited in increasing bin order, exactly as the `if w != 0.0`
guard admitted them, so the floating-point rounding sequence is unchanged.

Two allocation fixes ride along, and matter more for section 3 than for this
number: `log_mel_into` takes caller-owned scratch (the padded buffer alone is
~1.9 MB and was allocated per call), and `encode_chunks_individually` now
takes `&[impl AsRef<[f32]>]`, so ingest passes borrowed chunks instead of
cloning 1.9 MB per chunk.

## 3. Parallel Mel Across Chunks

- [x] 3.1 Add `rayon` as a dependency
- [x] 3.2 Move the per-frame scratch buffers (`src/mel.rs:144-145`) from per-call to per-task so `log_mel` can run concurrently
- [x] 3.3 Compute a track's chunk spectrograms in parallel in `encode_batch`, collecting results in chunk order
- [x] 3.4 Add a test asserting per-chunk embeddings and their ordering are identical under parallel and serial execution
- [x] 3.5 Confirm the 2.1 mel bit-identity test still passes
- [x] 3.6 Re-measure and record; note the interaction with the ONNX thread pool from section 4

### 3.6 Parallel mel: 2.00 ms → 0.55 ms per chunk at 16 chunks

`mel_batch` against the same serial loop, in-process so both share one
`MelExtractor`; minimum of 10 runs after 2 warm-up runs, release build,
10 rayon threads. Batch sizes cover the real range — `extract_chunks` yields
`clamp(floor(duration / 45), 4, 16)` chunks.

| chunks | serial | parallel | per chunk (serial) | per chunk (parallel) | speedup |
|---|---|---|---|---|---|
| 4 | 9.16 ms | 4.38 ms | 2.29 ms | 1.09 ms | 2.09x |
| 8 | 16.51 ms | 5.21 ms | 2.06 ms | 0.65 ms | 3.17x |
| 12 | 24.03 ms | 6.80 ms | 2.00 ms | 0.57 ms | 3.54x |
| 16 | 31.94 ms | 8.85 ms | 2.00 ms | **0.55 ms** | 3.61x |

Speedup rises with batch size and plateaus around 3.6x on 10 cores. It does
not approach 10x, and the shape of the table says why: a 4-chunk batch cannot
use more than 4 cores, and even at 16 chunks the work is a short burst that
must still be scheduled and joined. The transform is also cheap enough after
section 2 that memory traffic — a 1.9 MB padded buffer per chunk — is a real
share of it.

Against the 1.3 baseline the mel phase is now **21.5 ms → 0.55 ms** of wall
time per chunk at 16 chunks, a 39x reduction. That is the combination of
section 2's 11.1x and this section's 3.6x, and it moves mel from 25% of
per-chunk cost to under 1%.

**Interaction with section 4.** These numbers were taken with mel running
alone. In ingest, `mel_batch` and the ONNX session's intra-op pool both want
all 10 cores, but they want them at different times: mel finishes for the
whole batch before `session.run` is called. The two do not overlap within a
batch, so the contention is between rayon's idle workers and ONNX's, not
between active work. Task 4.4 re-measures the pinned thread count with this
in place rather than assuming it carries over.

**Bit-identity holds.** `mel_batch_matches_serial` compares each parallel row
against the serial `log_mel` of the same chunk, bit for bit, and asserts every
row is distinct so a permutation could not pass unnoticed — ordering matters
here because each embedding is stored against a chunk offset. The 2.1 fixture
test also still passes, so `ANALYZER_VERSION` still does not move.

## 4. ONNX Thread Count by Measurement

- [x] 4.1 Make the intra-op thread count configurable for measurement purposes
- [x] 4.2 Measure inference cost per chunk at 4, 6, 8 and 10 threads on the 48-track set, repeating enough to distinguish the results from noise
- [x] 4.3 Pin the winning value with the measurement table recorded in a comment, following the precedent in `build_session`
- [x] 4.4 Re-measure after section 3 lands, since parallel mel and the ONNX pool now compete for the same cores; record whichever combination wins

### 4.2–4.4 Eight intra-op threads, on a 10-core machine

`CURRIA_ONNX_THREADS` (4.1) sets the intra-op count, following the
`CURRIA_CHUNK_BATCH` precedent. `examples/sweep_onnx_threads.rs` builds one
session per candidate, keeps all four live in the same process, and times them
round-robin — so a background process cannot advantage whichever candidate
happened to run while the machine was quiet. That matters: a first attempt
that ran each thread count as a separate process, while an unrelated CPU-heavy
job was running, produced a table that disagreed with itself.

Best of 7 rounds after one warm-up round, ms per chunk:

| chunks/batch | 4 threads | 6 | **8** | 10 |
|---|---|---|---|---|
| 4 | 25.51 | 24.82 | **24.72** | 25.77 |
| 8 | 26.93 | 25.28 | **25.15** | 26.19 |
| 16 | 27.55 | 26.69 | **25.90** | 26.97 |

**8 wins at every batch size**, so `MAX_ONNX_THREADS = 8` is pinned in
`src/embeddings.rs`, capped by `available_parallelism` so a smaller machine is
not oversubscribed.

The margin is only ~4%, which on its own would not be worth acting on. What
makes it actionable is reproducibility: three independent runs agreed to
within 1% and produced the identical ordering 8 < 6 < 10 < 4 at all three
batch sizes. The effect is real, just small.

The finding worth stating plainly: **using all 10 cores is slower than using
8**. Past 8, the HTSAT graph's parallel sections are short enough that
synchronising more workers costs more than the extra width returns.

**4.4 is satisfied by the same table, not a separate run.** These numbers were
taken with section 3 already in place, so `mel_batch`'s rayon pool was live
throughout. The two pools do not overlap within a batch — mel completes for
the whole batch before `session.run` is called — so what they contend for is
idle worker threads, not cores doing work. The winning combination is
therefore rayon at its default width with ONNX capped at 8.

**Caveat on the corpus.** Task 4.2 asked for the 48-track set; this machine
holds no library database, so the sweep uses synthetic chunks instead. That
substitution is sound here in a way it would not be for sections 5–8:
inference cost depends only on the feature tensor's shape, which is fixed at
`[batch, 1, 1001, 64]` for every chunk of every track. The only per-track
variable is the batch size, which the table sweeps directly across its full
range of 4–16.

Note the per-chunk figures above include the mel stage, since they time
`encode_chunks_individually` end to end. At ~0.55 ms mel against ~25 ms total
that is ~2%, identical across candidates.

## 5. Windowed Decoding

- [x] 5.1 Read `num_frames` and `sample_rate` from the container and derive `duration_secs` from them, without decoding
- [x] 5.2 Implement the full-decode fallback for containers reporting no frame count, and test that a track with no reported duration still ingests
- [x] 5.3 Implement seek-then-trim window extraction: seek to before the target offset, decode forward, and discard samples using the position reported by `SeekedTo` so the window begins at exactly the requested sample
- [x] 5.4 Add a test asserting a seek-decoded window is **bit-identical** to the corresponding range of a full decode, covering MP3, M4A and FLAC
- [x] 5.5 Add a test asserting a coarse or inexact seek does not shift chunk content — the chunk still starts at the requested sample
- [x] 5.6 Apply the short-track fallback threshold if 1.4 showed one is needed; otherwise record why it is not
- [x] 5.7 Verify peak RSS no longer scales with track length, using the longest track available
- [x] 5.8 Confirm chunk offsets remain deterministic across runs for a fixed container duration

### 5.3 A packet's frame index is `pts + trim_start`

`WindowedDecoder` selects a window from each packet's own timestamp rather
than from where the seek landed, so seek precision is an optimisation and
never a correctness input. That needs a rule for converting a packet timestamp
into an index on the playable timeline, and `examples/probe_pts_alignment.rs`
measured one rather than assuming it:

| file | first pts | first trim | start_ts | packets where `pts != frame index` |
|---|---|---|---|---|
| t180.mp3 | −1105 | (1105, 0) | 0 | 1 (the first) |
| t180_noxing.mp3 | 0 | (0, 0) | 0 | 461 (all at EOF) |
| t180.m4a | 0 | (0, 0) | 0 | 0 |
| t180.flac | 0 | (0, 0) | 0 | 0 |

Encoder delay arrives as a negative timestamp plus a matching `trim_start`,
and symphonia applies the trim inside the decoder — the delayed first MP3
packet emits 1152 − 1105 = 47 frames. So `max(pts + trim_start, 0)` is the
index of a packet's first emitted sample in all four cases. The `noxing`
mismatches are all tail packets emitting zero frames, because symphonia
truncates to the container's (bitrate-estimated, wrong) frame count; they
carry no audio and are skipped.

### 5.4 Pre-roll: how much, measured per codec

A seek lands at a packet boundary, but a codec carrying state across packets
does not immediately produce what a front-to-back decode would. Frames
differing from a full decode over a 0.5 s window taken mid-file:

| pre-roll | tone.mp3 | tone_noxing.mp3 | tone_nopns.m4a | tone.flac |
|---|---|---|---|---|
| 0 s | 1283 | 2208 | 1024 | 0 |
| 0.01 s | 1283 | 1056 | **0** | 0 |
| 0.024 s | 130 | 1056 | 0 | 0 |
| **0.05 s** | **0** | **0** | 0 | **0** |
| 0.25 s | 0 | 0 | 0 | 0 |

FLAC is stateless and needs none. AAC needs exactly one 1024-frame packet —
the MDCT overlap, visible as precisely 1024 differing frames at zero pre-roll.
MP3 needs between 0.024 s and 0.05 s. `SEEK_PREROLL_SECS` is pinned at
**0.5 s**, 10x the worst measured requirement, which costs 5% extra decoding
on a 10 s window.

A window starting at frame 0 has nowhere to pre-roll from, so `seek_before(0)`
reopens the file instead of seeking: a fresh decoder is by definition in the
state a full decode starts in.

### 5.4 AAC noise substitution is the one case that cannot be bit-identical

`tone.m4a` failed bit-identity at **every** pre-roll length, including ones
long enough to decode the entire file first — and the residual did not
correspond to any sample shift. Re-encoding the identical audio with
`-aac_pns 0` made it bit-identical at 0.01 s of pre-roll, which identifies the
cause: **perceptual noise substitution**.

PNS does not encode noise bands; it tells the decoder to *synthesise* them,
from a generator whose state depends on how many packets have been decoded
since the start of the stream. Those samples are therefore not determined by
the file's contents at all, and no decode strategy can reproduce them — the
previous full-decode implementation was not producing "the right" values
either, just a different arbitrary draw.

The size of the effect is measured and asserted rather than waved away:
against a 0.512 peak, the worst sample differs by **2.1e-5 (−93 dB)** and the
RMS error is **4.9e-6**. One least-significant bit of a 16-bit sample is
3.1e-5, so the discrepancy is smaller than the quantisation of the CD-quality
audio it came from. `aac_noise_substitution_is_the_only_inexact_case` holds it
below 1e-4; `seek_decoded_window_matches_full_decode` requires exact bit
equality for MP3 (with and without a Xing header), PNS-free M4A and FLAC.

Fixtures live in `tests/fixtures/audio/` — 6 s of synthetic tones generated
with `ffmpeg`, 352 KB in total, no library audio.

### 5.6 No short-track threshold, as 1.4 predicted

Setup measured at 0.1–0.6 ms against 4.6x–27x speedups at every duration, so
there is no track short enough for full decode to win. Confirmed end to end by
5.7's timings below, which include probe, seek and decode for the whole track:
even the 3-minute case is 3.4x faster windowed.

### 5.7 Peak RSS is set by chunk count, not track length

`extract_chunks_from_file` against the old decode-everything path, one process
per measurement so `ru_maxrss` is not carried over:

| track | chunks | windowed RSS | full-decode RSS | windowed | full decode |
|---|---|---|---|---|---|
| t180.mp3 (3 min) | 4 | **18 MB** | 78 MB | 68 ms | 230 ms |
| t420.mp3 (7 min) | 9 | **28 MB** | 171 MB | 102 ms | 462 ms |
| t4200.mp3 (70 min) | 16 | **41 MB** | 647 MB | 161 ms | 6375 ms |
| t4200.flac (70 min) | 16 | **40 MB** | 486 MB | 133 ms | 6516 ms |

The windowed column tracks chunk count, not duration: 4, 9 and 16 chunks at
1.9 MB each account for 7.6, 17 and 30 MB of it, and the two 70-minute tracks
land within 1 MB of each other despite one decoding 33% more bytes. The
full-decode column scales with length, which is the 1.19 GB baseline's cause.

Time falls with it: 3.4x on a 3-minute track, **39.6x** on a 70-minute one.

### 5.8 Determinism

`chunk_offsets_are_stable_across_runs_of_the_same_file` runs the whole path
twice on the same file and compares offsets and chunk audio bit for bit.
Offsets are a pure function of the container's duration
(`offsets_are_deterministic` covers the arithmetic), and the audio at each
offset no longer depends on decoder history — that is what 5.4 establishes.

## 6. Band-Limited Resampling

- [x] 6.1 Add the resampling dependency and pin the quality parameters chosen in 1.5 as named constants, documented as part of the analyzer version
- [x] 6.2 Replace linear-interpolation `resample` (`src/audio.rs:188-207`) with the band-limited resampler
- [x] 6.3 Decode each window with a fixed context margin on both sides, resample the padded span, then trim to exactly `CHUNK_DURATION_SECS × 48000` samples
- [x] 6.4 Verify the margin exceeds the resampler's filter length so the retained region is fully warmed up; assert this relationship in code rather than by comment
- [x] 6.5 Add an aliasing test: resample a tone above 24kHz from 96kHz to 48kHz and assert alias energy is far below the linear-interpolation baseline, with the measured attenuation recorded
- [x] 6.6 Add a test asserting a chunk's samples do not depend on the surrounding context — identical audio at different offsets in two files yields identical chunks
- [x] 6.7 Confirm every chunk is exactly 480,000 samples regardless of source rate and offset

### 6.1–6.3 The profile is pinned in code, and a margin makes it context-free

`rubato`'s `Fft` is constructed through `new_custom` with all four of 1.5's
choices written out — `RESAMPLER_CHUNK_FRAMES = 1024`,
`RESAMPLER_SUB_CHUNKS = 4` (256-frame sub-chunks),
`RESAMPLER_WINDOW = BlackmanHarris2`, `FixedSync::Input` — so a rubato upgrade
that changes `Fft::new`'s defaults cannot silently change what the encoder
sees. All four are documented as part of `ANALYZER_VERSION`'s coverage.

The filter carries state, which is a new failure mode the linear path did not
have: resampling an isolated 10 s window computes its first output samples
against silence rather than against the audio that actually precedes it. Two
things prevent that from making a chunk depend on where the decode began:

- **A resampler is built per window**, never shared. A reused one would make
  chunk *n* depend on chunks 0..n.
- **`RESAMPLE_MARGIN_SECS = 0.1` of real audio is decoded on each side** and
  discarded after resampling, so the retained region is warmed up by the
  track's own audio.

`fit_chunk` then trims to exactly `CHUNK_SAMPLES`, padding only when the track
itself ran out.

### 6.4 The margin is asserted against the filter delay, not assumed

`the_context_margin_exceeds_the_resampler_filter_delay` asks the constructed
resampler for its `output_delay()` and compares it against the margin, for
every rate the library can hold:

| source rate | margin (output frames) | filter delay | headroom |
|---|---|---|---|
| 8 000 | 4 800 | 768 | 6.3x |
| 11 025 | 4 802 | 640 | 7.5x |
| 22 050 | 4 800 | 320 | 15x |
| 44 100 | 4 800 | 160 | 30x |
| 96 000 | 4 800 | 64 | 75x |

0.1 s is 4 800 frames at the output rate regardless of input rate, while the
delay shrinks as the ratio approaches 1. The tightest case is the lowest rate
anything is likely to be stored at, and it still has 6x of headroom. Writing
this as a test rather than a comment means a future change to either the
margin or the resampler profile fails here instead of silently degrading the
first fraction of a second of every chunk.

### 6.5 Alias rejection: 3.7e-8 against linear's 1.0

`resampling_does_not_alias_ultrasonic_content` resamples a 30 kHz tone at
96 kHz down to 48 kHz. The tone is entirely above the output's 24 kHz Nyquist,
so *everything* in the output is alias energy and the peak is the whole
measurement. Against a linear-interpolation baseline kept in the test for
comparison:

| | peak alias residual | |
|---|---|---|
| linear interpolation | 1.0 | 0 dB |
| band-limited (pinned profile) | **3.7e-8** | **−148 dB** |

A 2.7e7x difference, confirming 1.5's spike end to end through the real
`resample`. The test asserts both halves — that the new path attenuates and
that the old one did not — so it would fail if the baseline were ever
"fixed" into agreement rather than the code actually improving.

### 6.6–6.7 Context independence and exact length

`chunk_audio_does_not_depend_on_surrounding_context` places identical audio at
two different offsets within two different surrounding signals and asserts the
extracted chunks are bit-identical. This is the property the per-window
resampler and the margin exist to provide, and it is what makes a chunk a
function of (track, offset) alone.

`every_chunk_is_exactly_ten_seconds_at_any_source_rate` sweeps 8 000, 11 025,
22 050, 44 100, 48 000 and 96 000 Hz against several lead-in lengths,
asserting 480 000 samples every time — including 48 000 Hz, where no
resampling happens at all, and the short-track case where the window is padded
rather than truncated.

One caller-visible change: `resample` now returns `Result`, because building a
resampler for an unsupported rate pair can fail. `examples/profile_ingest.rs`,
`examples/rechunk_variant.rs` and the two `tests/integration_tests.rs`
resample tests are updated. The upsample test previously asserted
linear-interpolation semantics on a 2-sample input (`result[0] == 0.0`); it now
asserts the contract that actually holds — exact output length, and a 1 kHz
tone passed through at unchanged amplitude.

## 7. Analyzer Version and Wiring

- [x] 7.1 Increment `ANALYZER_VERSION` to 3 in `src/analyzer.rs`, only after sections 5 and 6 have both landed, so the re-ingest is paid once
- [x] 7.2 Verify the existing skip logic recomputes version-2 rows without a flag and the cost banner reports the one-time cost before work begins
- [x] 7.3 Verify the existing analyzer-version check rejects models trained on version-2 embeddings with an actionable error
- [x] 7.4 Run the full test suite; confirm all tests pass and no dead code is left behind

### 7.1 One bump for three changes

`ANALYZER_VERSION = 3`, taken after both sections landed so the library pays
one re-ingest rather than two. The history entry names all three reasons the
audio moved — container-sourced duration, windowed decoding, band-limited
resampling — because "version 3" on its own does not tell a future reader
which of them a stored embedding predates.

The increment rule itself gained two clauses, which is 9.2's requirement
recorded here since it is the same edit:

- **the source of a track's duration**, since chunk placement is derived from
  it. 1.4 found an MP3 whose container reports 168 s for 180 s of audio; under
  version 2 its offsets came from a decoded length, under version 3 from the
  header, and those disagree.
- **how a chunk's samples are obtained** — decoding strategy, the resampler,
  and its pinned `RESAMPLER_*` / `RESAMPLE_MARGIN_SECS` constants.

Neither was previously covered: the old rule named chunk placement, the mel
front-end and the encoder, all of which could be unchanged while the samples
reaching CLAP differed.

### 7.2–7.3 The wiring already works off the constant

Both checks read `ANALYZER_VERSION` directly and needed no edit; verified by
reading the paths rather than assumed:

- `get_tracks_needing_embeddings` selects on `analyzer_version < ?1`, so
  version-2 rows are picked up by a plain `curria ingest` with no flag
  (`src/commands/ingest.rs:26`).
- `report_recomputation_cost` runs on the stale set *before* the progress bar
  starts, printing track count, hours of audio, CLAP passes, and the advice to
  back up the database (`src/commands/ingest.rs:37-40`, `:122-141`).
- `curria classify` bails when a stored model's `analyzer_version` is not
  exactly the current one, naming both versions and the two commands that fix
  it (`src/commands/classify.rs:19-31`). A pre-versioning model reads as
  "unknown (pre-versioning)" rather than as a number.

### 7.4 Full suite, and the dead code that isn't

107 tests pass: 34 lib, 34 in the binary, 39 integration. Two changes were
needed in `tests/integration_tests.rs`, both consequences of `resample`
returning `Result` — see the section 6 note on why the upsample test's
assertions changed rather than merely being unwrapped.

Dead-code sweep: the only warnings this change introduces are
`audio::load_audio` and `mel::log_mel` reported as unused *by the binary*.
Both are live public API — `load_audio` is used by `profile_ingest` and
`rechunk_variant` and by four tests, `log_mel` by the bit-identity tests and
by `log_mel_into`'s callers through the same code path — and they are flagged
for the same reason a dozen pre-existing `store.rs` items are: `main.rs`
compiles the modules itself and does not call them. One genuine leftover was
removed: `peak_db` in `examples/spike_resampler_quality.rs`, unused since the
alias probe was sharpened in 1.5. Clippy is clean on every file this change
touched.

## 8. Validation on the Real Library

- [x] 8.1 Re-measure per-chunk and per-track cost against the 1.3 baseline and record the phase-by-phase comparison
- [x] 8.2 Record peak RSS against the 1.19 GB baseline
- [x] 8.3 Re-ingest the full library on a **copy** of the database; confirm 0 failures and record the chunk count against the previous 8,152, explaining any difference via the duration-source change
- [x] 8.4 Retrain on the stored `holdout` split with the same fixed hyperparameters (2000 epochs, lr 0.01) and report overall, format-stratified and duration-stratified held-out accuracy against the recorded 80.2% / 11.2 pp / 16.9 pp
- [x] 8.5 Frame the accuracy result honestly: the audio genuinely changed, so a small movement in either direction is expected; state what would count as a real regression before reading the number
- [x] 8.6 Spot-check that `--match-section` offsets still point at the audio they claim, now that windows are decoded rather than sliced
- [x] 8.7 Re-run dedup and record any shift in the 47 detected groups; do not adjust the threshold without evidence
- [x] 8.8 Confirm no library paths, embeddings, or tag-derived personal data are committed with the change

All of section 8 ran against a **copy** of the real 1011-track library at
`/tmp/nico_v3/library.db`; the original was never opened by this build.

### 8.1 86.7 ms → 37.1 ms per chunk, 0.77 s → 0.25 s per track

`examples/profile_ingest.rs --limit 20`, the same harness and the same 20
tracks as the 1.3 baseline (20 tracks, 135 chunks, 110.5 min of audio):

| phase | baseline | now | speedup | parallelism now |
|---|---|---|---|---|
| hash | 1.5 ms | 1.3 ms | 1.2x | 0.71x |
| decode + resample | 33.1 ms | **8.7 ms** | **3.8x** | 1.00x |
| mel | 21.5 ms | **0.6 ms** | **35.8x** | 5.27x |
| inference | 30.6 ms | 26.5 ms | 1.15x | 5.20x |
| **total** | **86.7 ms** | **37.1 ms** | **2.34x** | |

Per track: **0.77 s → 0.25 s (3.1x)**. Average parallelism **2.07x → 4.07x**.

The decode row is the one worth reading twice, because it got *cheaper while
doing more work*: it now also runs the band-limited resampler, which 1.5
measured at ~3 ms per chunk against linear's ~0.5 ms. Windowed decoding
absorbed that 2.5 ms and returned 3.8x on top of it.

The whole real ingest, not the harness: **315.84 s wall for 1011 tracks**
(`/usr/bin/time -l curria ingest`), 1240.2 s CPU, **3.93x** average
parallelism. That is 0.312 s/track and 38.7 ms/chunk including SQLite writes,
the schema migration and the progress bar — within 4% of the harness figure,
which is the cross-check that the harness is not flattering the result. The
same library under the baseline would have taken ~13 minutes; it now takes
**5.3**.

### 8.2 Peak RSS: 1.19 GB → 1.03 GB, and now flat in library size

Like-for-like (same harness, same 20 tracks): **1.19 GB → 1.03 GB**, a 13%
reduction. That is a much smaller headline than 5.7's 647 MB → 41 MB on a
70-minute track, and the reason is worth recording rather than hiding:

| tracks | peak RSS |
|---|---|
| 1 | 0.66 GB |
| 5 | 0.70 GB |
| 20 | 1.03 GB |
| 100 | 1.17 GB |
| 300 | 1.07 GB |
| 1011 (real ingest) | 1.28 GB |

**The floor is the model, not the music.** One track already costs 0.66 GB —
the CLAP session, its weights and ONNX Runtime's arena, all paid before a
single sample is decoded. Audio buffers are now a minority of the total, so
shrinking them 16x moves the total by 13%.

What did change is the *shape*: RSS is now flat in both track length and
library size (1.03–1.28 GB from 20 to 1011 tracks) rather than growing with
whatever the longest track in the set happens to be. The baseline's 1.19 GB
was measured on a 20-track sample and was not an upper bound — 5.7 shows a
single 70-minute track contributing 647 MB to it. The library holds 19 tracks
over 900 s, so that exposure was real and is now gone.

### 8.3 Exactly 8,152 chunks again, 0 failures

`1011 succeeded, 0 failed, 1011 total, 8152 chunk embeddings written (analyzer
version 3)` — the **identical** count to version 2.

This is the task's "explain any difference via the duration-source change", and
the answer is that there is no difference to explain, which is itself the
finding. Chunk placement now derives from the container header rather than
from a decoded length, and those two could have disagreed. They agree on all
1011 tracks, including the two the archived version-2 run singled out:

| ext | tagged duration | chunks stored | chunks predicted from tag |
|---|---|---|---|
| .mp3 | 315.0 s | 6 | 7 |
| .mp3 | 450.0 s | 9 | 10 |

These are the only two tracks in the library sitting a hair above an exact
multiple of 45 s, and they were one-low under version 2 as well. The container
reports the same fractionally-under duration the decoder did, so
`floor(d / 45)` lands identically.

1.4's `noxing` warning — an MP3 whose container reports 168 s for 180 s of
audio — did not materialise here: no track in this library lacks a Xing header
badly enough to move a chunk count. It remains a real hazard for other
libraries, which is why 7.1 folded the duration source into `ANALYZER_VERSION`.

### 8.4–8.5 What would count as a regression, stated first

On a 182-track held-out split one track is **0.55 pp**, so movement of two or
three tracks is noise and carries no information. Before reading the number,
the two outcomes that would have counted as real regressions:

1. **The audio-only headline falling more than ~3 pp** (≈5 tracks, clear of
   split noise), which would say the new sample path lost information CLAP was
   using.
2. **The format gap widening materially** — the specific risk this change
   carries. Windowed decoding is codec-dependent by construction: 5.4 measured
   that MP3 and AAC need pre-roll and FLAC does not, and 5.4's PNS finding
   means AAC cannot be bit-identical at all. If that asymmetry mattered, it
   would show up as m4a and mp3 diverging further than they already do.

Neither occurred. `examples/baseline_confounds`, identical code, the identical
stored `holdout` split (735 train / 182 held out, 917 labeled tracks), 2000
epochs at lr 0.01:

| variant | held-out v2 → v3 | format gap v2 → v3 | duration gap v2 → v3 |
|---|---|---|---|
| A. confounded (537-d) | 78.0% → **77.5%** | 13.8 → **14.5 pp** | 16.4 → **17.5 pp** |
| B. audio-only (512-d, shipped) | 80.2% → **80.2%** | 11.2 → **11.2 pp** | 16.9 → **16.9 pp** |

Majority-label floor 60.4%, unchanged. Variant B's per-stratum breakdown is
identical too — m4a (n=153) 78.4%, mp3 (n=29) 89.7%, 200-400s 74.7%,
400-600s 85.5%, 600-900s 91.7% — so the *set* of correctly classified held-out
tracks did not change at all.

**Is that too good to be true?** It is the first thing to check, because "the
number didn't move" is exactly what a no-op re-ingest would produce. Three
pieces of evidence say the audio genuinely changed:

- **Variant A moved**, on all three metrics (−0.5 pp overall, +0.7 pp format,
  +1.1 pp duration). A and B are trained on the same embeddings by the same
  code in the same process; A could not move if the embeddings had not.
- The ingest log shows 8,152 rows written at analyzer version 3 after the
  stored embeddings were cleared.
- Sections 5 and 6 changed what reaches CLAP in three measured ways, one of
  them a ~160 dB change in alias rejection.

A direct blob comparison against the version-2 embeddings is not available:
`/tmp/nico_full` holds the *pre-migration* fixed-4-chunk schema, not the
adaptive version-2 database, and that database no longer exists on this
machine. Variant A's movement is the substitute evidence.

The honest reading, then: the embeddings moved, but by less than the distance
to the classifier's decision boundary for every one of the 182 held-out
tracks. That is the outcome this change was aiming for — it is a performance
change, and it explicitly must not be an accuracy change. The 2.7e7x
improvement in alias rejection (6.5) was expected to help only the 96 kHz
tracks, of which this library has few.

`curria train`'s own deterministic 734/183 split gives **78.1% / 19.8 pp /
12.6 pp**, matching the archived version-2 figure for that split exactly. The
gap between 80.2% and 78.1% is the split, not the model, as the archived
change already established.

### 8.6 Offsets check out, mechanically over all 8,152 chunks

Rather than eyeballing a few results, every stored chunk was checked against
the track's tagged duration:

| check | result |
|---|---|
| chunks whose 10 s window runs past the tagged end | **0** |
| chunks starting before the 5% mark | **0** |
| closest approach of any chunk end to the tagged end | 5.5 s short |
| tracks whose first offset is off 5%·d by >0.5 s | **0** of 1011 |
| tracks whose last offset is off (95%·d − 10 s) by >0.5 s | **0** of 1011 |
| worst first-offset deviation | **0.00 s** |
| worst last-offset deviation | 0.05 s |

The 0.00 s worst first-offset deviation is itself the confirmation that
placement now comes from the container: offsets are an exact function of the
reported duration, with no decode-dependent slack.

`search "solo piano with no drums" --match-section` returns sensible
in-track positions (4:11, 0:15, 6:26, 8:09, 0:11) with homogeneity between
0.52 and 0.92, and ranks two tracks the mean-pool query does not surface.

### 8.7 Dedup: 47 groups, identical composition

9 file-hash + 18 metadata + 20 embedding-similarity = **47**, matching version
2 group-for-group by method. The embedding-similarity groups still report
similarity 1.0000 and are genuine duplicates on inspection — the same
title/artist filed under two mood folders, or a `... 1.m4a` copy alongside the
original. **No threshold change**, per the task's instruction not to adjust it
without evidence; there is no evidence, because nothing shifted.

### 8.8 Nothing personal is committed

- No `.db`, `.sqlite`, `.csv`, or audio file is tracked, and none is newly
  added outside `tests/fixtures/audio/` (428 KB total, five synthetic
  `ffmpeg`-generated tone files whose only metadata tag is `encoder=Lavf`).
- No tracked or newly-added file contains a library path. The single match for
  `NICO MUSIC` is the pre-existing `/NICO MUSIC/` line in `.gitignore`, which
  is unmodified by this change.
- All validation artefacts live under `/tmp/nico_v3/` and `target/`, both
  outside the repository or ignored.
- New files added by this change: eight `examples/*.rs`, `src/analyzer.rs`,
  `src/eval.rs`, `tests/fixtures/mel_reference.f32` (synthetic, generated by
  integer arithmetic in `src/mel.rs`) and the five audio fixtures.

## 9. Documentation and Cleanup

- [x] 9.1 Record the per-phase before/after measurements in this file, as the previous change did
- [x] 9.2 Document the analyzer-version rule's new coverage: resampler quality parameters and the duration source are now part of it
- [x] 9.3 Update `examples/profile_ingest.rs` so its double-charged-mel caveat still matches how the code now works
- [x] 9.4 Re-evaluate whether pipelining decode against inference is still worth pursuing, using the final measured numbers, and record the conclusion either way

### 9.1–9.2 Where the record lives

The per-phase before/after table is **8.1**, with the per-section measurements
that produced it at 2.7 (mel front-end), 3.6 (parallel mel), 4.2–4.4 (ONNX
threads), 5.7 (windowed decode) and 6.5 (alias rejection). 9.2's
analyzer-version rule change is recorded at **7.1**, since it was the same
edit to `src/analyzer.rs`.

### 9.3 The harness caveat now matches the code

`examples/profile_ingest.rs` measured a pipeline that no longer exists: it
loaded whole tracks and sliced them. Its header and closing note now describe
what it actually does — `decode` calls `extract_chunks_from_file`, so it
covers probe, seek, windowed decode and resample for only the spans that get
embedded; `mel` calls `mel_batch`; and `inference` is derived as
`encode − mel` because `encode_chunks_individually` redoes the mel internally.

The double-charge caveat is kept and sharpened rather than dropped, because it
is still true and now matters *less*: mel was 25% of per-chunk cost at the
baseline and is 1.5% now, so the harness's wall time over-counts by ~0.6 ms
per chunk instead of ~21 ms. The note also states why a per-minute-of-audio
reading of `decode` would be meaningless — the harness prints the track's full
duration, but decode only touches 4–16 ten-second windows of it.

### 9.4 Pipelining: still worth doing, but not the version that was proposed

The original idea was to decode track *n+1* on a background thread while track
*n* infers. Against the final numbers:

- `decode` is the **only** phase still at 1.00x parallelism, and at 23.1% of
  harness wall it is the largest non-inference cost.
- The real ingest runs at **3.93x on 10 cores**, so ~60% of the machine is
  idle on average. There is room.
- Perfect overlap of `hash` + `decode` behind `inference` is a **27%** ceiling
  (1.35 s of 5.08 s).

So the opportunity survived the change — but section 5 created a strictly
better way to take it. **Each window already gets its own independent
decoder**, and 5.4/6.6 established that a chunk is a function of
`(track, offset)` alone, with no dependence on decoder history or surrounding
context. A track's 4–16 windows can therefore be decoded with `rayon` exactly
as `mel_batch` does, with no cross-track state, no producer thread, no bounded
channel, and no memory beyond the batch already holds. Section 3 measured
3.6x for precisely that pattern at 16 chunks.

Applying that factor: decode 8.7 → ~2.4 ms/chunk, total 37.1 → ~31 ms/chunk,
a further **16%** — over half the pipelining ceiling, for a fraction of the
complexity and none of the extra resident memory.

**Conclusion: pipelining is deferred, intra-track parallel decode is the
recommended follow-up.** Take it first and re-measure, because it changes the
case for pipelining rather than complementing it: once decode is parallel, the
serial residue is ~3.7 ms against ~26.5 ms of inference, and the cross-track
pipelining ceiling falls from 27% to ~12% — at which point the extra thread,
channel and resident track are probably not worth it. Neither belongs in this
change, which has already taken ingest from 13 minutes to 5.3.

> **Superseded by `parallel-track-ingest` (2026-09-24).** That change measured
> the cross-track win this recommendation left on the table: processing tracks
> concurrently (`--jobs 2` by default, one session per worker) takes the real
> 1011-track ingest from 415 s serial to **251.6 s (1.65x)** at 4.97x average
> parallelism, and subsumes the decode overlap rather than complementing it.
> Its task 7.5 re-measures this intra-track idea against the new baseline and
> concludes it is **not worth taking now** — the machine is already saturated
> by two workers' inference, and the remaining slack is the single writer, not
> serial decode. See `openspec/changes/parallel-track-ingest/tasks.md` 7.3/7.5.

### Cleanup: what was deleted, and what was deliberately kept

Removed: the two throwaway `bench_mel` / `bench_mel_old` examples used for
2.7, the `temp_bench` and `temp_preroll` in-test harnesses used for 3.6 and
5.4, the `probe_window_rss` example used for 5.7, and `peak_db` in
`examples/spike_resampler_quality.rs` (orphaned when 1.5's alias probe was
sharpened). No `TEMP` marker, `dbg!`, or scratch file survives in `src/`,
`examples/` or `tests/`.

Kept, because each one is the *evidence for a constant that is now pinned in
code*, and re-deriving it from scratch on new hardware would be the expensive
part:

| example | pins |
|---|---|
| `spike_decode_cost.rs` | why there is no short-track fallback (1.4, 5.6) |
| `spike_resampler_quality.rs` | the `RESAMPLER_*` profile (1.5, 6.1) |
| `probe_pts_alignment.rs` | `pts + trim_start` as the frame index (5.3) |
| `sweep_onnx_threads.rs` | `MAX_ONNX_THREADS = 8` (4.2–4.4) |
| `profile_ingest.rs` | the phase split itself (1.1, 8.1) |

Each carries a header saying what it measures and when to re-run it. The
alternative — deleting them and leaving the constants with only a comment —
is what makes a pinned value rot into a magic number.
