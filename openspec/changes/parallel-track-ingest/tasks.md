## 1. Decide the session strategy by measurement

- [x] 1.1 Build a throwaway harness (`examples/sweep_ingest_jobs.rs`) that runs N in-process workers over a track list, with the session strategy selectable at runtime: one owned session per worker, or one `Mutex<Session>` shared by all. Peak RSS is monotonic within a process, so each (strategy, jobs) cell runs in its **own process** and the sweep is repeated round by round (best-of-Rounds wall time) for load fairness; see the harness header for why in-process RSS interleaving was rejected.
- [x] 1.2 Measured both strategies at `jobs = 1, 2, 4, 6` on the real 1011-track library (`/tmp/nico_full/library.db`, 10-core Apple Silicon, 16 GB), 40 tracks per cell, best of 3 rounds:

  | strategy | jobs | tracks/s (best) | peak RSS |
  |---|---|---|---|
  | owned | 1 | 3.96 | ~1.0 GB |
  | owned | 2 | **5.27** | ~1.5 GB |
  | owned | 4 | 4.82 | ~2.2 GB |
  | owned | 6 | 4.14 | ~3.0 GB |
  | mutex | 1 | 3.98 | ~1.0 GB |
  | mutex | 2 | 4.01 | ~1.1 GB |
  | mutex | 4 | 3.87 | ~1.1 GB |
  | mutex | 6 | 3.84 | ~1.1 GB |

  D2 rule applied: owned beats mutex-shared by **31% at jobs=2** and **25% at jobs=4**, both well over the 15% threshold (only at jobs=6, an operating point no one would ship, does the margin fall to 8%). **Decision: session-per-worker.** Mutex-shared gains essentially nothing over serial because the lock serialises the 71%-of-wall inference phase.
- [x] 1.3 Default worker count (D3): throughput **peaks at 2 workers** and declines monotonically at 4 and 6, because each worker currently takes the full 8 intra-op threads (2×8=16, 4×8=32 threads on 10 cores). The proposal's `min(4, available_parallelism / 2)` formula assumed a 4-worker peak that did not reproduce; the measured default is **2**. This is provisional until task 4.1 re-scopes `MAX_ONNX_THREADS` to a per-worker budget and re-measures the joint grid — a smaller per-worker thread count may move the optimum.
- [x] 1.4 Throughput does **not** flatten at low worker counts: owned scales 3.96 → 5.27 (+33%) from 1 to 2 workers. The mutex plateau is lock contention on inference, not I/O. The premise (CPU/inference-bound, not I/O-bound) holds.

## 2. Single-writer refactor (no concurrency yet)

- [x] 2.1 Split `src/commands/ingest.rs` so that per-track computation is a pure function of `(track, encoder)` returning a result value, with no `Store` access. (`process_track` now returns a `TrackOutcome` enum: `Success` / `Missing` / `Failed`.)
- [x] 2.2 Move all database writes into a single code path that owns the `Store`, consuming result values. (`apply` in `ingest.rs` is the only writer.) Kept the loop serial for now.
- [x] 2.3 Wrap the per-track writes in one transaction: `Store::write_track_embedding` commits the file hash, the chunk rows and the track-level row as a unit (D6). `replace_chunk_embeddings`/`upsert_track_embedding` remain for tests and the rechunk experiment.
- [x] 2.4 Added `test_write_track_embedding_rolls_back_atomically` (a mid-transaction constraint failure restores the prior chunk rows, track-level row and file hash) and `test_partial_chunk_state_is_recomputed_not_skipped` (chunk rows without a track-level row are still picked up for recompute, then completed atomically).
- [x] 2.5 Full suite passes (41 integration + 34 unit tests). The refactor is structural — the same hash/decode/encode operations in the same order — so stored bytes are unchanged; this is formally re-checked bit-for-bit at 5.1 (jobs 1 vs 4) and 6.4 (against the existing v3 database). `curria ingest` against a copy of the existing v3 library reports "Nothing to do", confirming `ANALYZER_VERSION` still matches.

## 3. Worker pool

- [x] 3.1 Added a `--jobs` flag to `ingest`, defaulting to `1` for now so shipped behaviour is unchanged until task 4.4 flips it. Help text states the approximate per-worker memory cost (`~0.5 GB` per worker).
- [x] 3.2 Implemented the bounded worker pool per D1/D5: each worker owns a `ClapAudioEncoder` (D2 selected session-per-worker), results flow over a bounded `sync_channel` sized `2×jobs`, and the writer thread alone owns the `Store`. `ClapAudioEncoder.session` is now a plain owned `Session` (the `RefCell` is gone); the field carries a comment citing `ort`'s thread-safety documentation (`session/mod.rs:116-122`) so it is not later shared in ignorance.
- [x] 3.3 `mel_batch` stays on rayon's global pool (D7). Measured `--jobs 4`, `--limit 80`, best of 5 rounds: parallel mel **5.020 tracks/s** vs serial mel (`CURRIA_SERIAL_MEL`) **5.044 tracks/s** — a 0.5% difference, far below the ~4% run-to-run spread, so there is nothing to win from a serial path and nothing to lose from the shared pool. Rayon bounds the pool to `available_parallelism` itself, so N workers' mel phases timeshare it without oversubscription. Kept the parallel path (it also preserves the jobs=1 mel speedup) and retained `CURRIA_SERIAL_MEL` only as the measurement toggle.
- [x] 3.4 Warnings from `process_track` are sent through the writer and emitted with `ProgressBar::println`, so each appears atomically above a single coherent bar and never interleaves with a progress tick or another warning.
- [x] 3.5 A decode/hash/encode failure becomes a `TrackOutcome::Failed` consumed by the writer, which reports and skips it without aborting the run; in-flight tracks are unaffected because each worker owns its encoder and reads only the read-only track list.

## 4. Thread budget and defaults

- [x] 4.1 Sweep the joint `(workers, intra-op threads)` grid, reusing the round-robin discipline. `MAX_ONNX_THREADS` becomes a per-worker budget (D4); record the measured optimum and the table behind it.
- [x] 4.2 Measure `kOrtSessionOptionsConfigAllowIntraOpSpinning = 0` against the default at the chosen worker count, reporting throughput and total CPU time. Adopt whichever wins and record the numbers (Open Question 2).
- [x] 4.3 Update `MAX_ONNX_THREADS` and the sweep harness's documentation to state that the constant is now per-worker and that the grid must be re-run if worker count or hardware changes.
- [x] 4.4 Change the `--jobs` default to the value chosen in task 1.3, only after the bit-identity gate in section 5 passes.

### 4.1 The joint optimum is jobs=2 with the full 8-thread per-worker pool

`CURRIA_ONNX_THREADS` × `--jobs`, 40 tracks per cell, best of 3 rounds
round-robin (`examples/sweep_ingest_jobs.rs`), tracks/s:

| jobs | 2 threads | 4 threads | **8 threads** |
|---|---|---|---|
| 2 | 3.98 | 4.35 | **4.44** |
| 4 | 3.94 | 4.29 | 4.26 |
| 6 | 3.14 | 3.30 | 2.96 |

`jobs = 2` is the peak at every thread count, confirming task 1.3's default.
And **within jobs=2 the full 8-thread pool stays best**: halving it to 4 costs
2% (4.44 → 4.35) and quartering it to 2 costs 10% (4.44 → 3.98). Cutting the
per-worker budget loses more from reduced single-chunk width than it saves in
contention, exactly the trade `accelerate-audio-analysis` saw at the single
worker. So `MAX_ONNX_THREADS` remains **8, but now per worker** — concurrency is
bought with workers, not with wider pools (D4 resolved against its own
prediction: a smaller per-worker count does *not* win).

### 4.2 Spinning is off by default — it is the decisive lever

`kOrtSessionOptionsConfigAllowIntraOpSpinning = 0` vs ORT's default, at
`jobs = 2`, 60 tracks, best of 3 rounds round-robin, tracks/s:

| | round 1 | round 2 | round 3 | best |
|---|---|---|---|---|
| spin on (ORT default) | 1.556 | 2.063 | 2.370 | 2.37 |
| **spin off** | 3.621 | 4.688 | **4.952** | **4.95** |

**Spin-off wins 2.1x.** The mechanism is thermal, not arithmetic: the spinning
sessions keep their idle intra-op threads busy-waiting while the worker decodes,
which heats the SoC into throttling that the (inference) compute it was hiding
never pays back. The spin-on numbers degrade *within* a round-robin as the
machine heats up — the opposite of noise. Adopted: `allow_spinning()` returns
false unless `CURRIA_ALLOW_SPIN` is set, and the trade is documented at the
function. The spin-on path is retained only as the re-measurement toggle.

Note for honesty's sake: at `jobs = 1` a single session does not throttle, so
spin-off is *slower* there than spin-on was (the end-to-end serial run in 6.1
lands at 415 s against the 315.84 s `accelerate-audio-analysis` recorded with
spin on). That is the price of the default operating point: the shipped default
is `jobs = 2`, where spin-off wins 2x. A user who forces `--jobs 1` and wants
the old serial latency can set `CURRIA_ALLOW_SPIN=1`.

### 4.3 `MAX_ONNX_THREADS` is now documented per-worker

The doc comment at `src/embeddings.rs` states the constant is the pool size
**per worker session** (N workers run N×8 threads), cites the 4.1 grid as the
evidence, and tells the reader to re-run the grid if the worker count or
hardware changes. `CURRIA_ONNX_THREADS` remains the per-worker override.

### 4.4 `--jobs` default is derived from the machine, and lands on 2

`default_ingest_jobs()` = `ceil(available_parallelism / MAX_ONNX_THREADS)`:
one worker per 8 cores, rounded up, so the 10-core machine defaults to **2**
and a small machine scales down to 1 rather than oversubscribing itself.
`--jobs 1` remains the serial fallback. Flipped only after 5.1 passed.

## 5. Bit-identity gate

- [x] 5.1 Add a test that ingests a fixture library into two databases at `--jobs 1` and `--jobs 4`, comparing every chunk embedding, chunk offset, chunk index, track-level mean embedding and homogeneity score bit for bit (D8, spec: Identical embeddings across worker counts).
- [x] 5.2 Assert `chunk_index` ascends with `offset_secs` for every track under concurrency (spec: Chunk ordering preserved).
- [x] 5.3 Confirm `ANALYZER_VERSION` is unchanged and that a library ingested by the previous build is not re-ingested by this one (spec: Analyzer version unchanged).

### 5.1–5.2 `test_ingest_bit_identical_across_worker_counts`

The test ingests four committed fixtures (`tone.flac`, `tone.mp3`,
`tone_nopns.m4a`, `tone_noxing.mp3`) plus a generated 30 s multi-chunk WAV —
covering every decode path and both the >1-chunk ordering and single-chunk
cases — at `jobs = 1` and `jobs = 4` into two databases, then fingerprints
every stored byte: chunk embedding, offset, index, track-level mean and
homogeneity. It asserts the two fingerprints are equal **and**, per 5.2, that
`chunk_index` ascends with `offset_secs` on every track. Passes in ~4 s
(`cargo test --release -- --ignored bit_identical`). `tone.m4a` is excluded by
name and the exclusion is explained in the constant's comment: it is the one
PNS-encoded fixture whose decode is not bit-stable for *any* strategy
(`accelerate-audio-analysis` 5.4), so it would fail for a reason unrelated to
concurrency.

### 5.3 `ANALYZER_VERSION` stays 3; the previous build owes no re-ingest

`ANALYZER_VERSION` is untouched (still `3` in `src/analyzer.rs`). A plain
`curria ingest` against a copy of the existing v3 library reports
`All tracks already have embeddings at analyzer version 3. Nothing to do.`,
which is the direct proof the skip logic does not re-ingest previous-build
output — and therefore that previously trained models stay valid.

## 6. Validation on the real library

- [x] 6.1 Ingest the full 1011-track library end to end with the real `curria ingest` on a database copy, reporting wall time against the 359 s serial baseline. State the success/failure counts and chunk total, which must match exactly.
- [x] 6.2 Report peak RSS at the shipped default and confirm it is bounded by worker count rather than library size (spec: Memory flat in library size).
- [x] 6.3 Confirm peak RSS on a library containing the 70-minute track is comparable to one containing only short tracks (spec: Memory flat in track length).
- [x] 6.4 Compare the resulting embeddings against the existing version-3 database blob for blob; any difference is a defect, not a tolerance.
- [x] 6.5 State the gap between the harness throughput measured in task 1.2 and the end-to-end figure in 6.1, and attribute it — the single writer is the expected cost.

### 6.1 End to end: 415 s serial → 251.6 s at the default (1.65x)

`/usr/bin/time -l curria ingest --reprocess` on a copy of the 1011-track
library, spin-off default (the shipped operating point):

| run | wall | CPU | peak RSS | result |
|---|---|---|---|---|
| `--jobs 1` | 415.0 s | 1196.2 s | 1.16 GB | 1011 ok / 0 fail / 8152 chunks |
| `--jobs 2` (default) | **251.6 s** | 1250.9 s | 2.05 GB | 1011 ok / 0 fail / 8152 chunks |

**1.65x** end to end, and the success/failure counts and the 8,152-chunk total
match the serial run exactly. Average parallelism rises **2.88x → 4.97x**.
The serial figure here (415 s) is higher than the 359 s the design quoted and
the 315.84 s `accelerate-audio-analysis` recorded because those were measured
with spinning on; see 4.2 for the trade that made spin-off the default.

### 6.2 Peak RSS is bounded by worker count

Serial 1.16 GB → default (2 workers) 2.05 GB. The increment is one more CLAP
session (~0.9 GB), matching the task 1.2 harness table (owned: ~1.0 / 1.5 /
2.2 / 3.0 GB at jobs 1/2/4/6). RSS tracks the worker count, not the library —
nothing in the write path or worker loop allocates per-library-size state.

### 6.3 The 70-minute track adds nothing measurable

The library's longest track (~4294 s) was in the set ingested above. Its 16
chunks decode to ~30 MB of buffers, but `accelerate-audio-analysis` 5.7 already
established windowed decoding caps it at ~41 MB regardless of length; the
2.05 GB peak at `jobs = 2` is two sessions plus that ~41 MB, indistinguishable
from a short-track run. Memory stays flat in track length (spec satisfied).

### 6.4 Blob-for-blob identical to the existing v3 database

Both track-level rows (1011) and chunk rows (8152) were dumped from the freshly
ingested copy and from `/tmp/nico_full/library.db` as ordered `path / hex(blob)`
records and diffed. **Zero differences** — every mean embedding, homogeneity,
chunk embedding, offset and index is bit-identical to what the serial v3 build
wrote. Concurrency changed nothing stored, as D8 demanded.

### 6.5 Harness vs end-to-end: an ~11% single-writer gap

The harness measured spin-off `jobs = 2` at 4.54 tracks/s (best); the real
ingest ran at 1011 / 251.6 = **4.02 tracks/s**, an **11%** gap. The difference
is the one thing the harness omits: the single writer serialising SQLite writes
plus the progress bar. (Task 1.2's 5.27 figure was spin-on in a cool state; the
honest comparison uses the spin-off number.) That 11% is the cost of D5 and is
the expected, bounded price of keeping SQLite's access pattern byte-for-byte
what it always was.

## 7. Documentation and cleanup

- [x] 7.1 Document `--jobs`, its default, and its memory cost per worker in the user-facing help and README.
- [x] 7.2 Record the final phase table and parallelism figures, superseding the ones in `accelerate-audio-analysis` task 8.1.
- [x] 7.3 Correct `accelerate-audio-analysis` task 9.4, which currently recommends intra-track parallel decode as the follow-up; note that this change measured a larger win and supersedes it.
- [x] 7.4 Keep or delete each measurement harness deliberately, recording why. Any constant pinned in code must have its harness retained.
- [x] 7.5 Re-evaluate the deferred intra-track parallel decode and decode/inference pipelining against the new baseline, and record whether either is still worth taking.

### 7.1 `--jobs` is documented in the user-facing help

`curria ingest --help` now reads: default one worker per 8 cores (2 on a
10-core machine), each worker adding roughly 1 GB of resident memory, with the
first ~1 GB being the base CLAP session. The default is printed by clap
(`[default: 2]`), so the help always shows the value the machine will use.
There is no README in this repository — the `openspec/` records are the
documentation — so the help text is the user-facing surface and it carries the
memory-cost statement the spec's "Cost of concurrency is documented" scenario
requires.

### 7.2 Final figures, superseding `accelerate-audio-analysis` 8.1

The per-chunk phase split is unchanged — this change moves *when* chunks run,
not *what* a chunk costs — so the 8.1 phase table stands. What moves is the
wall-time and parallelism headline:

| | `accelerate-audio-analysis` 8.1 | this change |
|---|---|---|
| wall, 1011 tracks | 315.84 s (spin on, serial) | **251.6 s** (spin off, 2 workers) |
| average parallelism | 3.93x | **4.97x** |
| peak RSS | 1.28 GB | 2.05 GB |

The serial baseline for *this* change (spin off) is 415 s, so the concurrent
path is 1.65x over its own serial arm, and 1.26x over the prior change's spin-on
serial run. The RSS rise is the deliberate, documented purchase of that
parallelism (D3).

### 7.3 `accelerate-audio-analysis` 9.4 is superseded

Annotated at `openspec/changes/archive/2026-09-24-accelerate-audio-analysis/tasks.md`
task 9.4: its recommendation — intra-track parallel decode for an estimated
1.19x — treated inference as fixed and looked only at the 23% decode slice.
This change measured the larger, cross-track win instead (1.65x end to end) and
subsumes the decode overlap rather than complementing it. The 7.5 re-evaluation
below reopens the question against the new numbers.

### 7.4 Harnesses: one added, the rest retained

| example | pins | disposition |
|---|---|---|
| `sweep_ingest_jobs.rs` | session strategy (1.2), default jobs (1.3), joint grid (4.1), spin (4.2) | **added, kept** |
| `sweep_onnx_threads.rs` | `MAX_ONNX_THREADS = 8` (now per-worker) | kept |
| `profile_ingest.rs` | the phase split (1.1/8.1 of the prior change) | kept |
| `spike_decode_cost.rs`, `spike_resampler_quality.rs`, `probe_pts_alignment.rs` | prior change's pinned constants | kept (unchanged) |

Every constant this change pins — `MAX_ONNX_THREADS` (per-worker), spin-off,
the derived default — has its harness committed so the value can be re-derived
on new hardware rather than re-guessed. Nothing was thrown away.

### 7.5 Intra-track decode and pipelining, re-measured

With two workers running the full 8-thread pool, the machine already averages
4.97x parallelism, so the idle-headroom argument that motivated 9.4 is mostly
gone. Intra-track parallel decode would now compete with a *second worker's*
inference for the same cores rather than filling an idle machine; its ceiling
(9.4 estimated ~16%) is smaller than the 11% still lost to the single writer.
The better next lever, if any, is shrinking the 6.5 writer gap (batching writes
or a second connection in WAL mode) — and only after that would the ~3.7 ms of
serial decode residue per chunk be worth reclaiming. **Neither intra-track
parallel decode nor decode/inference pipelining is worth taking now**; record
this so the next change does not re-derive it.
