# Spec Delta

## MODIFIED Requirements

### Requirement: Multi-format audio loading
The system MUST load audio files in MP3, WAV, AIFF, FLAC, M4A/AAC and ALAC formats using the `symphonia` crate. A file whose format or codec cannot be decoded MUST fail with a user-visible warning naming the file, and ingestion MUST continue with the remaining files.

#### Scenario: Load supported audio format
- **WHEN** a home with MP3, WAV, AIFF, FLAC, M4A/AAC or ALAC files
- **THEN** each file is decoded successfully and proceeds to embedding generation

#### Scenario: Unsupported audio format
- **WHEN** ingest encounters a file whose container or codec cannot be decoded
- **THEN** a warning naming that file is reported, the file is counted as a failure, and ingestion continues with the remaining files

### Requirement: Incremental ingest with skip-existing
The ingest pipeline MUST check the database before processing each file, separately for the CLAP embedding and the tagging embedding. A file MUST be skipped only when both are present at their current versions. Where one is missing or at an older version, that one MUST be computed without being asked, and the other MUST NOT be recomputed. Recomputation MUST be resumable. An option MUST force recomputation of both embeddings regardless of version.

#### Scenario: Resumable ingest
- **WHEN** ingest is interrupted and re-run
- **THEN** tracks with both embeddings at their current versions are skipped, and only the missing embeddings are computed

#### Scenario: Analyzer version upgrade
- **WHEN** ingest is run after an upgrade that changed chunk placement, the mel front-end, or the encoder
- **THEN** all CLAP embeddings at the older analyzer version are recomputed automatically, the one-time cost is reported to the user before work begins, and the operation is resumable

#### Scenario: Force reprocess
- **WHEN** ingest is run with reprocessing forced
- **THEN** all tracks are re-embedded, overwriting existing embeddings

#### Scenario: Existing library gains tagging embeddings
- **WHEN** ingest is run on a library whose tracks have current CLAP embeddings and no tagging embeddings
- **THEN** the number of tracks and the amount of audio to process are reported before work begins, a tagging embedding is computed for every track, and the stored CLAP embeddings are unchanged

### Requirement: Concurrent track processing
The ingest pipeline MAY process multiple tracks concurrently. The number of tracks in flight MUST be bounded and user-configurable by the client, defaulting to a value derived from `std::thread::available_parallelism`. A failure on one track MUST NOT abort the run or affect the result of any other track. Because ONNX Runtime's inference call is not thread-safe, no encoder session, for either embedding, may be executed by more than one thread at a time; the implementation MUST enforce this through the type system rather than by convention.

#### Scenario: Default concurrency
- **WHEN** ingest is run without a worker count
- **THEN** tracks are processed concurrently at a bounded default derived from the machine's available parallelism, and the ingest summary reports the same success and failure counts a serial run would report

#### Scenario: Explicit concurrency
- **WHEN** ingest is run with one worker
- **THEN** exactly one track is processed at a time

#### Scenario: No concurrent execution of one session
- **WHEN** ingest runs with more than one worker
- **THEN** no encoder session has its inference call entered by two threads simultaneously, and this is guaranteed by ownership or exclusive locking rather than by discipline

#### Scenario: Failure isolation under concurrency
- **WHEN** one track fails to decode while other tracks are in flight
- **THEN** that track is reported as failed, every other in-flight track completes normally, and the run continues to completion

### Requirement: Bounded and predictable ingest memory
Peak resident memory during ingest MUST be bounded by the configured worker count, and MUST NOT grow with library size or with the duration of any individual track. The relationship between the worker count and peak memory MUST be documented, so that a safe value can be chosen for a memory-constrained machine before starting rather than discovering the cost by exhausting memory.

#### Scenario: Memory flat in library size
- **WHEN** a 10,000-track library and a 100-track library are ingested at the same worker count
- **THEN** peak resident memory is comparable between the two runs

#### Scenario: Memory flat in track length
- **WHEN** a library containing a 70-minute track is ingested
- **THEN** peak resident memory is comparable to a run over only short tracks at the same worker count

#### Scenario: Cost of concurrency is documented
- **WHEN** a developer reads the documentation of the worker count
- **THEN** the approximate additional resident memory per worker is stated

### Requirement: Atomic per-track persistence
A track's chunk embedding rows and its track-level embedding row MUST be committed as a single unit. An ingest interrupted mid-run MUST NOT leave a track with a partial set of chunk rows, so that the existing skip-existing logic cannot mistake a partially written track for a complete one.

#### Scenario: Interrupted concurrent ingest
- **WHEN** ingest with four workers is interrupted while several tracks are in flight
- **THEN** every track present in the database has its complete set of chunk rows and its track-level row, and no track is represented by a partial set

#### Scenario: Resume after interruption
- **WHEN** an interrupted concurrent ingest is re-run
- **THEN** completed tracks are skipped, the tracks that were in flight are recomputed from scratch, and the final database is identical to one produced by an uninterrupted run

### Requirement: Progress reporting
Ingest MUST report its progress to the client, from which tracks completed and time remaining can be shown. Because per-track cost varies with duration, progress and time estimation MUST be weighted by total audio duration rather than track count. When more than one track is in flight, the reports MUST describe aggregate progress rather than one worker's.

#### Scenario: Progress display
- **WHEN** ingest is running
- **THEN** the client receives progress as each track finishes

#### Scenario: Duration-weighted estimation
- **WHEN** a library contains a mix of 2-minute and 70-minute tracks
- **THEN** the estimated time remaining reflects remaining audio duration, not remaining track count

#### Scenario: Concurrent progress updates
- **WHEN** several workers complete tracks at overlapping times
- **THEN** the reported progress advances by each completed track's audio duration, and the final count equals the number of tracks processed

### Requirement: Analyzer version tracking
Every stored embedding MUST record the `analyzer_version` under which it was computed. The version MUST be incremented whenever chunk placement, the mel front-end, or the audio encoder changes. Trained models MUST record the `analyzer_version` of the embeddings they were trained on.

#### Scenario: Version recorded on ingest
- **WHEN** a track is embedded
- **THEN** the current analyzer version is stored on each chunk embedding row

#### Scenario: Stale model rejected
- **WHEN** an operation attempts to use a model whose recorded analyzer version does not match the current one
- **THEN** an actionable error is shown naming the version mismatch and saying that the model must be trained again, and no attempt is made to load the weights

### Requirement: Stored embeddings independent of concurrency
Stored embeddings MUST be a function of the track alone, never of the worker count, the scheduling order, or which worker processed the track. For any given track, the chunk embeddings, chunk offsets, chunk indices, track-level mean embedding and homogeneity score produced under any worker count MUST be bit-identical to those produced by a serial run. Because no chunk's contents change, this requirement MUST NOT cause `ANALYZER_VERSION` to be incremented.

#### Scenario: Identical embeddings across worker counts
- **WHEN** the same library is ingested with one worker and again with four
- **THEN** every stored chunk embedding, chunk offset, chunk index, track-level mean embedding and homogeneity score is bit-identical between the two runs

#### Scenario: Analyzer version unchanged
- **WHEN** this change is released
- **THEN** `ANALYZER_VERSION` is unchanged, embeddings computed by the previous release are not recomputed, and previously trained models remain valid

#### Scenario: Chunk ordering preserved
- **WHEN** a track is ingested concurrently with others
- **THEN** its chunk rows carry `chunk_index` values ascending with `offset_secs`, matching the serial ordering

### Requirement: Tagging embedding versioned independently
Every tagging embedding MUST record the version of the encoder and front end that produced it. This version MUST be separate from the CLAP `analyzer_version`, so that changing one encoder does not cause the other's embeddings to be recomputed. A change to window placement affects both and MUST increment both.

#### Scenario: Tagging encoder changes
- **WHEN** the tagging encoder's version is incremented and ingest is run
- **THEN** every tagging embedding is recomputed and no CLAP embedding is

### Requirement: Missing tagging model reported before work begins
When an operation needs the tagging model file and it is not present, the operation MUST fail before processing any track, with an error naming the expected location and how to produce the file. Operations that do not need it MUST work without it.

#### Scenario: Ingest without the model file
- **WHEN** ingest has tagging embeddings to compute and the model file is absent
- **THEN** an error names the expected path and the script that creates it, and no track is processed

#### Scenario: Search without the model file
- **WHEN** a search is run and the model file is absent
- **THEN** the search completes normally

### Requirement: Tagging embedding reproducible
A track's tagging embedding MUST NOT depend on the worker count, the scheduling order or which other tracks are processed. Where hardware acceleration prevents bit-identical output, embeddings of the same track under any configuration MUST have a cosine similarity of at least 0.9999. This tolerance MUST NOT apply to CLAP embeddings.

#### Scenario: Worker count does not matter
- **WHEN** the same library is ingested with one worker and again with four
- **THEN** each track's two tagging embeddings have a cosine similarity of at least 0.9999

#### Scenario: Acceleration unavailable
- **WHEN** hardware acceleration cannot load the tagging model
- **THEN** ingest continues on the CPU, reports that it did so, and produces embeddings within the same tolerance
