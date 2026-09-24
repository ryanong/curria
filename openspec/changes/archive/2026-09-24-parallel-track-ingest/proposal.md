## Why

Ingest uses about a third of the machine. The `accelerate-audio-analysis` change
took the 1011-track library from ~13 minutes to 5.3, but the pipeline still
processes one track at a time and averages **3.9x parallelism on 10 cores**.

The cause is now understood rather than suspected. That change measured CLAP's
HTSAT graph running *slower* at 10 ONNX intra-op threads than at 8, and pinned
`MAX_ONNX_THREADS = 8` accordingly. The correct reading of that result is that a
**single batch** cannot saturate the machine — not that the machine is saturated.
Independent batches can. A measurement confirms it: holding the total intra-op
thread budget fixed at 8 and splitting it across concurrent workers raises
throughput **1.59x**, and letting workers take 8 threads each raises it **1.75x**.

| workers | intra-op threads each | throughput | vs. today |
|---|---|---|---|
| 1 (shipped) | 8 | 4.12 tr/s | 1.00x |
| 2 | 4 | ~5.5 tr/s | 1.34x |
| 4 | 2 | ~6.5 tr/s | **1.59x** |
| 2 | 8 | 6.02 tr/s | 1.46x |
| 4 | 8 | 7.23 tr/s | **1.75x** |
| 6 | 8 | 6.96 tr/s | 1.69x |

Two passes, consistent ordering, on a 10-core Apple Silicon machine with
background load present. Every row was measured as **separate processes**, so
each worker held its own ONNX session. The equal-budget rows are the important
ones: they rule out thread oversubscription as the explanation, which means the
win is real concurrency rather than an artifact of asking the OS for more
threads. They do **not** show that a single shared session would perform the
same — that question is open and belongs to `design.md`.

This also supersedes the follow-up recommended in `accelerate-audio-analysis`
task 9.4, which proposed parallelising decode *within* a track for an estimated
1.19x. That estimate treated inference as a fixed cost and looked only at the
23% decode slice. It was wrong in the direction that matters: the larger win is
across tracks, and it subsumes the decode overlap rather than complementing it.

## What Changes

- Ingest processes **N tracks concurrently** through a bounded worker pool
  instead of one at a time. Worker count is configurable and defaults to a value
  derived from `available_parallelism`.
- The **CLAP session strategy is the central design question**, not a detail.
  ONNX Runtime's `Run` is not thread-safe, and `ort` enforces that with
  `&mut self`; its documentation recommends one session per thread. So the two
  viable shapes trade throughput against memory — a session per worker
  (measured 1.75x at 4 workers, ~3.6 GB) or one session behind a mutex
  (inference serialises, estimated ~1.4x ceiling, ~1 GB). `design.md` resolves
  this by measurement rather than assumption.
- `MAX_ONNX_THREADS` is **re-scoped from a global to a per-worker budget**, and
  its pinned value is re-derived by measurement in the new shape. The existing
  value of 8 was measured for a single-worker pipeline and does not carry over.
- Database writes are **funnelled through a single writer**, so SQLite sees the
  same serial write pattern it does today.
- Progress reporting and per-track error handling keep their current semantics:
  duration-weighted progress, one failed track never aborting the run, and a
  resumable ingest.
- **No change to what a chunk contains.** `ANALYZER_VERSION` does not move, and
  stored embeddings must be bit-identical to those the serial path produces.
  This is a throughput change only; if it alters a single embedding it has
  failed.

Explicitly out of scope: pipelining decode against inference, and intra-track
parallel decode. Both target the same idle cores this change claims, so
evaluating them before this lands would measure the wrong baseline.

## Capabilities

### New Capabilities

<!-- None. This changes how existing ingest behaviour is executed, not what it produces. -->

### Modified Capabilities

- `audio-ingestion`: adds a requirement that track processing MAY proceed
  concurrently while stored embeddings remain independent of worker count and
  scheduling order; constrains progress reporting, failure isolation and
  resumability to hold unchanged under concurrency; and records that the
  concurrency level is user-configurable.

## Impact

**Code**
- `src/commands/ingest.rs` — the per-track loop becomes a worker pool; progress
  and error aggregation move behind a shared handle; results are written by one
  owner.
- `src/embeddings.rs` — `ClapAudioEncoder` holds `RefCell<Session>`, which is
  `!Sync` and cannot cross a thread boundary as written. It becomes either
  per-worker or mutex-guarded; `MAX_ONNX_THREADS` changes meaning and value;
  `CURRIA_ONNX_THREADS` keeps working as a per-worker override.
- `src/store.rs` — write path is exercised from a single thread; connection
  ownership and any `&mut self` receivers on the write path may need revisiting.
- `src/main.rs` — a `--jobs` flag on `ingest`.

**Dependencies** — none new. `rayon` is already a dependency, added by
`accelerate-audio-analysis` for `mel_batch`; whether the pool composes with a
per-track pool or is replaced by explicit threads is a design question.

**Interactions**
- Peak RSS rises with worker count, and by how much is this change's main
  trade-off. The cheap option — one session shared freely across workers — is
  **unavailable**: ONNX Runtime's `Run` is not thread-safe, and doing it anyway
  is undefined behaviour rather than a performance question.
- `mel_batch`'s rayon usage now runs inside concurrently-executing tracks, so
  nested parallelism needs a deliberate answer rather than an accidental one.

**Users** — ingest gets faster and uses more memory. No re-ingest is required,
no stored data changes, and no command changes behaviour beyond speed. The
memory increase is the user-visible cost, and must be bounded, documented and
chosen by the user rather than discovered by them.

**Record correction** — `accelerate-audio-analysis` task 9.4 recommends
intra-track parallel decode as the follow-up. That recommendation is superseded
by this proposal and should be annotated rather than silently left standing.
