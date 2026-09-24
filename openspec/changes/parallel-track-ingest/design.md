## Context

`accelerate-audio-analysis` reduced ingest of the 1011-track library from ~13
minutes to 5.3, but left the pipeline processing one track at a time. The
measured average parallelism is **3.9x on a 10-core machine**, and the final
per-chunk phase split explains where the idle capacity sits:

| phase | cost/chunk | share of wall | parallelism |
|---|---|---|---|
| hash | 1.3 ms | 3.5% | 0.71x |
| decode + resample | 8.7 ms | 23.1% | 1.00x |
| mel | 0.6 ms | 1.5% | 5.27x |
| inference | 26.5 ms | 71.4% | 5.20x |

Inference dominates wall time and still only reaches 5.2x while being given 8
intra-op threads. That is the key fact: the HTSAT graph cannot saturate the
machine from a **single batch**, which is also why task 4.2 measured 8 threads
beating 10. The remedy is more concurrent batches, not wider ones.

The binding constraint on how to do that is external and non-negotiable.
**ONNX Runtime's `Run` is not thread-safe.** `ort` 2.0.0-rc.13 enforces this by
taking `&mut self`, and documents it at `session/mod.rs:116-122`:

> `run_*` methods take `&mut self` not because they mutate internal state, but
> because various ONNX Runtime internals — like certain EP allocators or
> statistics trackers — are not thread safe. Previous versions of `ort` that
> allowed concurrent inference often saw crashes and memory corruption [...]
> If you need concurrent inference, we recommend creating one session per
> thread.

`ClapAudioEncoder` currently holds `RefCell<Session>` (`src/embeddings.rs:289`),
which is `!Sync` and cannot cross a thread boundary at all. So the obvious
design — share one encoder, run inference from many threads — is not a
performance trade-off to evaluate. It is undefined behaviour.

## Goals / Non-Goals

**Goals:**
- Process multiple tracks concurrently, capturing a meaningful share of the
  measured 1.75x throughput headroom.
- Keep stored embeddings bit-identical to the serial path, so `ANALYZER_VERSION`
  does not move and no re-ingest is owed.
- Keep peak memory bounded, predictable, and chosen by the user rather than
  discovered by them.
- Never execute one ONNX session from two threads, enforced by types.

**Non-Goals:**
- Intra-track parallel decode and decode/inference pipelining. Both target the
  same idle cores this change claims; measuring them against today's baseline
  would attribute the same headroom twice.
- Changing chunk placement, the mel front-end, the resampler, or the encoder.
- Multi-process or distributed ingest.
- Making `search`, `classify` or `train` concurrent.

## Decisions

### D1: A bounded worker pool over tracks, with one owned session per worker

Each worker owns a `ClapAudioEncoder` outright. No sharing, no locking on the
inference path, and `RefCell` can become a plain `Session` because the encoder
is never aliased.

Considered and rejected:

- **One session behind a `Mutex`.** Safe and memory-flat, but it serialises the
  phase that is 71% of wall time. The arithmetic ceiling is `37.1 / 26.5 =
  1.40x`, against 1.75x measured for independent sessions. It is not obviously
  wrong — it buys most of the win at a third of the memory — and it is cheap to
  build, so **task 1.2 measures it rather than assuming the arithmetic holds**.
  D2 records how the choice is made.
- **Sharing one session freely.** Undefined behaviour. Excluded on correctness.
- **`rayon::par_iter` over tracks.** Rayon's work-stealing gives no control over
  how many tracks are in flight, and each task would need its own session;
  binding a session to a rayon worker thread is awkward and fragile. Explicit
  threads with a bounded channel make the memory bound obvious.

### D2: Session strategy chosen by measurement, with memory as the tie-breaker

Task 1.2 measures session-per-worker against mutex-shared at matched worker
counts, reporting throughput **and** peak RSS for both. The decision rule is
fixed in advance so the result cannot be rationalised after the fact:

> Adopt session-per-worker only if it beats mutex-shared by more than 15% in
> throughput. Otherwise adopt mutex-shared, which is flat in memory.

15% is chosen because it is comfortably larger than the ~4% run-to-run spread
observed in the task 4.2 thread sweep, so the comparison is not decided by
noise.

### D3: Default worker count is capped by memory, not just by cores

If D2 selects session-per-worker, the default must account for ~0.66 GB of
resident memory per session. The default is
`min(4, available_parallelism / 2)`, not `available_parallelism`, because the
measurement shows throughput peaking at 4 workers and *declining* at 6, so a
higher default costs memory and buys nothing. If D2 selects mutex-shared, the
memory constraint largely disappears and the default is re-derived in task 1.2.

`--jobs 1` must reproduce today's behaviour exactly, so it remains available as
a fallback and as the control arm in the bit-identity test.

### D4: `MAX_ONNX_THREADS` becomes a per-worker budget and is re-measured

The pinned value of 8 was measured for a single-worker pipeline. With N workers
it becomes a per-worker figure, and N × 8 threads on a 10-core machine is
oversubscription. The equal-budget experiment already indicates the right answer
is smaller — 4 workers × 2 threads beat 1 worker × 8 threads by 1.59x using the
identical total budget — but the joint optimum over (workers, threads) is
unmeasured. Task 4.1 sweeps the grid, reusing `examples/sweep_onnx_threads.rs`'s
round-robin discipline so background load cannot favour one candidate.

### D5: A single writer owns the database

`Store` holds a `rusqlite::Connection`, which is `Send` but `!Sync`, so it
cannot be shared across workers. Workers compute and send a completed result
over a channel; one thread owns the `Store` and performs every write. This keeps
SQLite's access pattern byte-for-byte what it is today, avoids `SQLITE_BUSY`
entirely, and keeps write ordering deterministic.

Considered and rejected: `Mutex<Store>` (equivalent contention, worse
ergonomics, and it invites writes from arbitrary threads later); WAL mode with
per-worker connections (a schema-level change to solve a problem the channel
does not have).

### D6: Per-track persistence becomes atomic

Today a track is written in two statements — `replace_chunk_embeddings` then
`upsert_track_embedding` (`src/commands/ingest.rs:193-202`). An interruption
between them leaves chunk rows with no track-level row. Serially this is a
narrow window on one track; with N workers in flight it is N times likelier, and
the skip-existing query could then treat a partial track as complete. Both
writes move into one transaction.

This is a latent bug in the current serial code, not one this change introduces.
It is fixed here because concurrency widens it.

### D7: Nested parallelism is bounded deliberately

`mel_batch` uses rayon inside a track. With N tracks in flight, N rayon
invocations compete for the global pool. Mel is now only 1.5% of per-chunk cost,
so the simplest correct answer is likely best: leave `mel_batch` on the global
rayon pool and let it serialise across workers, or call the serial path when
`--jobs > 1`. Task 3.3 measures both rather than guessing, since the wrong
choice here shows up as oversubscription rather than as a wrong answer.

### D8: Bit-identity is the acceptance gate, not a nice-to-have

The whole change is justified only if the output is unchanged. A test ingests a
fixture library at `--jobs 1` and `--jobs 4` into two databases and compares
every chunk embedding, offset, index, mean embedding and homogeneity score bit
for bit. Because each chunk is already a pure function of `(track, offset)` —
established by `accelerate-audio-analysis` tasks 5.4 and 6.6 — there is no
mechanism by which scheduling could change a value, so any difference indicates
a real defect such as shared mutable scratch.

## Risks / Trade-offs

**[Memory growth surprises a user on a small machine]** → D3 caps the default at
4 workers rather than core count; the `--jobs` help text states the per-worker
cost; and D2's decision rule actively prefers the memory-flat option unless the
throughput difference is decisive.

**[ONNX Runtime thread-safety is violated by accident later]** → D1 gives each
worker an owned session, so the type system forbids aliasing; the encoder stops
being `RefCell`-wrapped, removing the interior-mutability escape hatch. A
comment at the session field records why, citing the `ort` documentation, so a
future "optimisation" to share it is not made in ignorance.

**[Throughput gain is smaller in the real ingest than in the harness]** → The
measurements used `profile_ingest`, which does not write to the database. D5's
single writer is a new serialisation point. Task 5.1 measures the real
`curria ingest` end to end and reports against the 359 s baseline, so the
headline claim rests on the shipped path rather than the harness.

**[Interleaved stderr from concurrent workers makes warnings unreadable]** →
Warnings from `process_track` (short-chunk warnings, decode failures) currently
interleave with the progress bar. Under concurrency they also interleave with
each other. Warnings are routed through the same handle that owns the progress
bar so each is emitted atomically above it.

**[More in-flight decoding increases I/O pressure]** → Windowed decoding reads
only the spans it embeds, and the phase table shows hash at 0.71x parallelism
(I/O-bound) against decode at 1.00x (CPU-bound). If I/O becomes the limit it
will appear as throughput flattening at low worker counts in task 1.2's sweep,
which is the same measurement that picks the default.

**[The 1.75x headroom does not survive on other hardware]** → Every figure here
comes from one 10-core Apple Silicon machine with background load present. The
default is derived from `available_parallelism` rather than hardcoded, `--jobs`
lets a user override it, and the sweep harness is committed so the numbers can
be re-derived rather than re-guessed.

## Migration Plan

No data migration. `ANALYZER_VERSION` does not move, stored embeddings are
unchanged, and no other command's behaviour changes.

Rollback is reverting the commit: the on-disk format is untouched, so a database
written by the concurrent ingest is fully usable by the previous build.

Staged delivery, so the risky part is isolated:

1. D5's single-writer split and D6's transaction land first, with `--jobs`
   absent. This is a refactor with no concurrency and no behaviour change,
   verifiable by the existing suite.
2. The worker pool and `--jobs` land second, defaulting to 1 so the shipped
   behaviour is unchanged until the bit-identity gate (D8) passes.
3. The default moves off 1 only after tasks 1.2 and 4.1 have chosen the session
   strategy and thread budget by measurement.

## Open Questions

1. **Session-per-worker or mutex-shared?** The central question. Resolved by
   task 1.2 under D2's pre-committed 15% rule. Everything downstream — the
   default worker count, the thread budget, the memory documentation — depends
   on the answer, which is why it is measured first.
2. **Does ORT thread-pool spinning penalise idle workers?** No spin control is
   configured today, so ORT's intra-op threads spin-wait. With N sessions that
   could mean N × threads spinning while their worker decodes, inflating CPU
   without inflating throughput. Task 4.2 measures
   `kOrtSessionOptionsConfigAllowIntraOpSpinning = 0` against the default; it
   may matter more than the thread count itself.
3. **Should `--jobs` also govern `dedup` and `import`?** Both walk the library
   and neither is concurrent. Out of scope here, but if `--jobs` is introduced
   as an `ingest`-only flag it may need to become global later. Deliberately
   deferred until there is a second caller that wants it.
