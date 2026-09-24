## 1. Decide the session strategy by measurement

- [ ] 1.1 Build a throwaway harness (extend `examples/profile_ingest.rs` or add `examples/sweep_ingest_jobs.rs`) that runs N in-process workers over a track list, with the session strategy selectable at runtime: one owned session per worker, or one `Mutex<Session>` shared by all. Sweep candidates round-robin within a single process and repeat the whole sweep, as `examples/sweep_onnx_threads.rs` does, so background load cannot favour one candidate.
- [ ] 1.2 Measure both strategies at `jobs = 1, 2, 4, 6`, reporting throughput (tracks/s) **and** peak RSS for each cell. Apply D2's pre-committed rule: adopt session-per-worker only if it beats mutex-shared by more than 15% in throughput; otherwise adopt mutex-shared. Record the full table and the resulting decision in this file before writing any production code.
- [ ] 1.3 From the same table, derive the default worker count (D3) and record the reasoning, including the worker count at which throughput stops improving.
- [ ] 1.4 Record whether throughput flattens at low worker counts, which would indicate I/O rather than CPU is the limit and would invalidate the premise of the change.

## 2. Single-writer refactor (no concurrency yet)

- [ ] 2.1 Split `src/commands/ingest.rs` so that per-track computation is a pure function of `(track, encoder)` returning a result value, with no `Store` access.
- [ ] 2.2 Move all database writes into a single code path that owns the `Store`, consuming result values. Keep the loop serial for now.
- [ ] 2.3 Wrap `replace_chunk_embeddings` and `upsert_track_embedding` in one transaction so a track's chunk rows and track-level row commit as a unit (D6, spec: Atomic per-track persistence).
- [ ] 2.4 Add a test that an ingest interrupted between the two writes leaves no track with chunk rows but no track-level row, and that re-running recomputes it.
- [ ] 2.5 Verify the existing suite passes unchanged and that a full ingest of the test fixtures produces byte-identical rows to before the refactor.

## 3. Worker pool

- [ ] 3.1 Add a `--jobs` flag to `ingest`, defaulting to `1` for now so shipped behaviour is unchanged until task 4.4 flips it. Help text states the approximate per-worker memory cost (spec: Cost of concurrency is documented).
- [ ] 3.2 Implement the bounded worker pool per D1/D5: workers own or share the session according to task 1.2's decision, send completed results over a bounded channel, and one thread owns the `Store` and performs every write. Remove the `RefCell` around the session if D2 selected session-per-worker, and add a comment at the session field citing `ort`'s thread-safety documentation so it is not later shared in ignorance.
- [ ] 3.3 Decide `mel_batch`'s behaviour under concurrency (D7) by measuring both the global rayon pool and the serial path at `--jobs 4`; record the result and the choice.
- [ ] 3.4 Route per-track warnings through the progress bar handle so each is emitted atomically above a single coherent bar (spec: Concurrent progress updates).
- [ ] 3.5 Ensure a decode failure on one track is reported and skipped without aborting the run or affecting in-flight tracks (spec: Failure isolation under concurrency).

## 4. Thread budget and defaults

- [ ] 4.1 Sweep the joint `(workers, intra-op threads)` grid, reusing the round-robin discipline. `MAX_ONNX_THREADS` becomes a per-worker budget (D4); record the measured optimum and the table behind it.
- [ ] 4.2 Measure `kOrtSessionOptionsConfigAllowIntraOpSpinning = 0` against the default at the chosen worker count, reporting throughput and total CPU time. Adopt whichever wins and record the numbers (Open Question 2).
- [ ] 4.3 Update `MAX_ONNX_THREADS` and the sweep harness's documentation to state that the constant is now per-worker and that the grid must be re-run if worker count or hardware changes.
- [ ] 4.4 Change the `--jobs` default to the value chosen in task 1.3, only after the bit-identity gate in section 5 passes.

## 5. Bit-identity gate

- [ ] 5.1 Add a test that ingests a fixture library into two databases at `--jobs 1` and `--jobs 4`, comparing every chunk embedding, chunk offset, chunk index, track-level mean embedding and homogeneity score bit for bit (D8, spec: Identical embeddings across worker counts).
- [ ] 5.2 Assert `chunk_index` ascends with `offset_secs` for every track under concurrency (spec: Chunk ordering preserved).
- [ ] 5.3 Confirm `ANALYZER_VERSION` is unchanged and that a library ingested by the previous build is not re-ingested by this one (spec: Analyzer version unchanged).

## 6. Validation on the real library

- [ ] 6.1 Ingest the full 1011-track library end to end with the real `curria ingest` on a database copy, reporting wall time against the 359 s serial baseline. State the success/failure counts and chunk total, which must match exactly.
- [ ] 6.2 Report peak RSS at the shipped default and confirm it is bounded by worker count rather than library size (spec: Memory flat in library size).
- [ ] 6.3 Confirm peak RSS on a library containing the 70-minute track is comparable to one containing only short tracks (spec: Memory flat in track length).
- [ ] 6.4 Compare the resulting embeddings against the existing version-3 database blob for blob; any difference is a defect, not a tolerance.
- [ ] 6.5 State the gap between the harness throughput measured in task 1.2 and the end-to-end figure in 6.1, and attribute it — the single writer is the expected cost.

## 7. Documentation and cleanup

- [ ] 7.1 Document `--jobs`, its default, and its memory cost per worker in the user-facing help and README.
- [ ] 7.2 Record the final phase table and parallelism figures, superseding the ones in `accelerate-audio-analysis` task 8.1.
- [ ] 7.3 Correct `accelerate-audio-analysis` task 9.4, which currently recommends intra-track parallel decode as the follow-up; note that this change measured a larger win and supersedes it.
- [ ] 7.4 Keep or delete each measurement harness deliberately, recording why. Any constant pinned in code must have its harness retained.
- [ ] 7.5 Re-evaluate the deferred intra-track parallel decode and decode/inference pipelining against the new baseline, and record whether either is still worth taking.
