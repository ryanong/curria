## ADDED Requirements

### Requirement: Concurrent track processing
The ingest pipeline MAY process multiple tracks concurrently. The number of tracks in flight MUST be bounded and user-configurable via a `--jobs` flag, defaulting to a value derived from `std::thread::available_parallelism`. A failure on one track MUST NOT abort the run or affect the result of any other track. Because ONNX Runtime's inference call is not thread-safe, no CLAP encoder session may be executed by more than one thread at a time; the implementation MUST enforce this through the type system rather than by convention.

#### Scenario: Default concurrency
- **WHEN** `curria ingest` is run without `--jobs`
- **THEN** tracks are processed concurrently at a bounded default derived from the machine's available parallelism, and the ingest summary reports the same success and failure counts a serial run would report

#### Scenario: Explicit concurrency
- **WHEN** `curria ingest --jobs 1` is run
- **THEN** exactly one track is processed at a time

#### Scenario: No concurrent execution of one session
- **WHEN** ingest runs with more than one worker
- **THEN** no CLAP encoder session has its inference call entered by two threads simultaneously, and this is guaranteed by ownership or exclusive locking rather than by discipline

#### Scenario: Failure isolation under concurrency
- **WHEN** one track fails to decode while other tracks are in flight
- **THEN** that track is reported as failed, every other in-flight track completes normally, and the run continues to completion

### Requirement: Bounded and predictable ingest memory
Peak resident memory during ingest MUST be bounded by the configured worker count, and MUST NOT grow with library size or with the duration of any individual track. The relationship between `--jobs` and peak memory MUST be documented, so that a user on a memory-constrained machine can choose a safe value before starting rather than discovering the cost by exhausting memory.

#### Scenario: Memory flat in library size
- **WHEN** a 10,000-track library and a 100-track library are ingested at the same `--jobs` value
- **THEN** peak resident memory is comparable between the two runs

#### Scenario: Memory flat in track length
- **WHEN** a library containing a 70-minute track is ingested
- **THEN** peak resident memory is comparable to a run over only short tracks at the same `--jobs` value

#### Scenario: Cost of concurrency is documented
- **WHEN** a user consults `--jobs` help text or the ingest documentation
- **THEN** the approximate additional resident memory per worker is stated

### Requirement: Stored embeddings independent of concurrency
Stored embeddings MUST be a function of the track alone, never of the worker count, the scheduling order, or which worker processed the track. For any given track, the chunk embeddings, chunk offsets, chunk indices, track-level mean embedding and homogeneity score produced under any `--jobs` value MUST be bit-identical to those produced by a serial run. Because no chunk's contents change, this requirement MUST NOT cause `ANALYZER_VERSION` to be incremented.

#### Scenario: Identical embeddings across worker counts
- **WHEN** the same library is ingested with `--jobs 1` and again with `--jobs 4`
- **THEN** every stored chunk embedding, chunk offset, chunk index, track-level mean embedding and homogeneity score is bit-identical between the two runs

#### Scenario: Analyzer version unchanged
- **WHEN** this change is released
- **THEN** `ANALYZER_VERSION` is unchanged, embeddings computed by the previous release are not recomputed, and previously trained models remain valid

#### Scenario: Chunk ordering preserved
- **WHEN** a track is ingested concurrently with others
- **THEN** its chunk rows carry `chunk_index` values ascending with `offset_secs`, matching the serial ordering

### Requirement: Atomic per-track persistence
A track's chunk embedding rows and its track-level embedding row MUST be committed as a single unit. An ingest interrupted mid-run MUST NOT leave a track with a partial set of chunk rows, so that the existing skip-existing logic cannot mistake a partially written track for a complete one.

#### Scenario: Interrupted concurrent ingest
- **WHEN** `curria ingest --jobs 4` is interrupted while several tracks are in flight
- **THEN** every track present in the database has its complete set of chunk rows and its track-level row, and no track is represented by a partial set

#### Scenario: Resume after interruption
- **WHEN** an interrupted concurrent ingest is re-run
- **THEN** completed tracks are skipped, the tracks that were in flight are recomputed from scratch, and the final database is identical to one produced by an uninterrupted run

## MODIFIED Requirements

### Requirement: Progress reporting
The ingest command MUST display a progress bar showing tracks completed, tracks remaining, and estimated time remaining. Because per-track cost varies with duration, progress and time estimation MUST be weighted by total audio duration rather than track count. When more than one track is in flight, the display MUST remain a single coherent progress bar reporting aggregate progress rather than one bar per worker, and MUST NOT be corrupted by concurrent updates.

#### Scenario: Progress display
- **WHEN** `curria ingest` is running
- **THEN** a progress bar is displayed via `indicatif` showing real-time progress

#### Scenario: Duration-weighted estimation
- **WHEN** a library contains a mix of 2-minute and 70-minute tracks
- **THEN** the estimated time remaining reflects remaining audio duration, not remaining track count

#### Scenario: Concurrent progress updates
- **WHEN** several workers complete tracks at overlapping times
- **THEN** a single progress bar advances by each completed track's audio duration, the rendered output is not interleaved or duplicated, and the final count equals the number of tracks processed
