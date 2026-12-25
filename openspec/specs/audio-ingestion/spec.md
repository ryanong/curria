# audio-ingestion Specification

## Purpose

Define how audio files are decoded, resampled and embedded during ingest: which
formats are supported, how chunks are placed and persisted, the guarantees that
make stored embeddings reproducible, and the analyzer version that governs
recomputation.

## Requirements

### Requirement: Multi-format audio loading
The system MUST load audio files in MP3, WAV, AIFF, FLAC, M4A/AAC and ALAC formats using the `symphonia` crate. A file whose format or codec cannot be decoded MUST fail with a user-visible warning naming the file, and ingestion MUST continue with the remaining files.

#### Scenario: Load supported audio format
- **WHEN** `curria ingest` is run on a directory containing MP3, WAV, AIFF, FLAC, M4A/AAC or ALAC files
- **THEN** each file is decoded successfully and proceeds to embedding generation

#### Scenario: Unsupported audio format
- **WHEN** `curria ingest` encounters a file whose container or codec cannot be decoded
- **THEN** a warning naming that file is printed to stderr, the file is counted as a failure, and ingestion continues with the remaining files

### Requirement: Multi-chunk CLAP embedding generation
For each track, the system MUST extract `clamp(floor(duration_secs / 45), 4, 16)` audio chunks, evenly spaced across the span from 5% to 95% of the track's total duration. Each chunk MUST be exactly 10 seconds long. `duration_secs` MUST be derived from the duration reported by the audio container; when the container reports no duration, the system MUST fall back to decoding the file in full to determine it.

The system MUST decode only the audio spans it embeds, rather than decoding a whole file and discarding the unused portion. Each chunk MUST be resampled to 48kHz mono before processing. Each chunk MUST be converted to a log-mel spectrogram and passed through the CLAP audio encoder. Each resulting 512-dimensional chunk embedding MUST be stored individually with its `chunk_index` and `offset_secs`. A track-level mean embedding MUST be derived from the chunk embeddings and stored alongside them.

#### Scenario: Chunk count derived from duration
- **WHEN** a track of 369 seconds is ingested
- **THEN** exactly 8 chunks are extracted (`floor(369/45) = 8`), evenly spaced between 5% and 95% of duration, each 10 seconds long

#### Scenario: Minimum chunk count for short tracks
- **WHEN** a track of 150 seconds is ingested (`floor(150/45) = 3`, below the minimum)
- **THEN** exactly 4 chunks are extracted, evenly spaced between 5% and 95% of duration

#### Scenario: Maximum chunk count for long tracks
- **WHEN** a track of 4294 seconds is ingested (`floor(4294/45) = 95`, above the maximum)
- **THEN** exactly 16 chunks are extracted, evenly spaced between 5% and 95% of duration

#### Scenario: Only embedded audio is decoded
- **WHEN** a 70-minute track yielding 16 chunks is ingested
- **THEN** only the spans required for those chunks are decoded, and peak memory does not scale with the track's full length

#### Scenario: Container reports no duration
- **WHEN** a file's container reports no frame count
- **THEN** the system decodes the file in full to determine its duration, extracts chunks as normal, and does not fail

#### Scenario: Per-chunk embeddings persisted
- **WHEN** a track is successfully ingested
- **THEN** one embedding row per chunk is stored, each carrying `chunk_index` and `offset_secs`, and a derived track-level mean embedding is stored

#### Scenario: Track shorter than the minimum chunk span
- **WHEN** a track is too short to place 4 non-overlapping 10-second chunks within the 5%-95% span
- **THEN** the system extracts as many non-overlapping chunks as fit, warns the user, and proceeds

### Requirement: Incremental ingest with skip-existing
The ingest pipeline MUST check the database before processing each file, separately for the CLAP embedding and the tagging embedding. A file MUST be skipped only when both are present at their current versions. Where one is missing or at an older version, that one MUST be computed without requiring a flag, and the other MUST NOT be recomputed. Recomputation MUST be resumable. A `--reprocess` flag MUST force recomputation of both embeddings regardless of version.

#### Scenario: Resumable ingest
- **WHEN** `curria ingest` is interrupted and re-run
- **THEN** tracks with both embeddings at their current versions are skipped, and only the missing embeddings are computed

#### Scenario: Analyzer version upgrade
- **WHEN** `curria ingest` is run after an upgrade that changed chunk placement, the mel front-end, or the encoder
- **THEN** all CLAP embeddings at the older analyzer version are recomputed automatically, the one-time cost is reported to the user before work begins, and the operation is resumable

#### Scenario: Force reprocess
- **WHEN** `curria ingest --reprocess` is run
- **THEN** all tracks are re-embedded, overwriting existing embeddings

#### Scenario: Existing library gains tagging embeddings
- **WHEN** `curria ingest` is run on a library whose tracks have current CLAP embeddings and no tagging embeddings
- **THEN** the number of tracks and the amount of audio to process are reported before work begins, a tagging embedding is computed for every track, and the stored CLAP embeddings are unchanged

### Requirement: Concurrent track processing
The ingest pipeline MAY process multiple tracks concurrently. The number of tracks in flight MUST be bounded and user-configurable via a `--jobs` flag, defaulting to a value derived from `std::thread::available_parallelism`. A failure on one track MUST NOT abort the run or affect the result of any other track. Because ONNX Runtime's inference call is not thread-safe, no encoder session, for either embedding, may be executed by more than one thread at a time; the implementation MUST enforce this through the type system rather than by convention.

#### Scenario: Default concurrency
- **WHEN** `curria ingest` is run without `--jobs`
- **THEN** tracks are processed concurrently at a bounded default derived from the machine's available parallelism, and the ingest summary reports the same success and failure counts a serial run would report

#### Scenario: Explicit concurrency
- **WHEN** `curria ingest --jobs 1` is run
- **THEN** exactly one track is processed at a time

#### Scenario: No concurrent execution of one session
- **WHEN** ingest runs with more than one worker
- **THEN** no encoder session has its inference call entered by two threads simultaneously, and this is guaranteed by ownership or exclusive locking rather than by discipline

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

### Requirement: Atomic per-track persistence
A track's chunk embedding rows and its track-level embedding row MUST be committed as a single unit. An ingest interrupted mid-run MUST NOT leave a track with a partial set of chunk rows, so that the existing skip-existing logic cannot mistake a partially written track for a complete one.

#### Scenario: Interrupted concurrent ingest
- **WHEN** `curria ingest --jobs 4` is interrupted while several tracks are in flight
- **THEN** every track present in the database has its complete set of chunk rows and its track-level row, and no track is represented by a partial set

#### Scenario: Resume after interruption
- **WHEN** an interrupted concurrent ingest is re-run
- **THEN** completed tracks are skipped, the tracks that were in flight are recomputed from scratch, and the final database is identical to one produced by an uninterrupted run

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

### Requirement: Analyzer version tracking
Every stored embedding MUST record the `analyzer_version` under which it was computed. The version MUST be incremented whenever chunk placement, the mel front-end, or the audio encoder changes. Trained models MUST record the `analyzer_version` of the embeddings they were trained on.

#### Scenario: Version recorded on ingest
- **WHEN** a track is embedded
- **THEN** the current analyzer version is stored on each chunk embedding row

#### Scenario: Stale model rejected
- **WHEN** a command attempts to use a model whose recorded analyzer version does not match the current one
- **THEN** an actionable error is shown naming the version mismatch and directing the user to run `curria train`, and no attempt is made to load the weights

### Requirement: Track homogeneity score
For each ingested track, the system MUST compute a homogeneity score defined as the mean pairwise cosine similarity between that track's own chunk embeddings, and store it with the track-level embedding. Tracks with fewer than two chunks MUST store a null homogeneity score.

#### Scenario: Homogeneity computed
- **WHEN** a track with 8 chunk embeddings is ingested
- **THEN** the mean pairwise cosine similarity across all 28 chunk pairs is computed and stored

#### Scenario: Homogeneity undefined for single-chunk tracks
- **WHEN** a track yields only one chunk
- **THEN** the homogeneity score is stored as `NULL` and no error is raised

### Requirement: Band-limited resampling
Resampling to the model's 48kHz input rate MUST apply a band-limiting filter, so that content above the target Nyquist frequency is attenuated rather than aliased into the audible band. Resampler quality parameters MUST be fixed in the implementation rather than inherited from library defaults, and MUST be treated as part of the analyzer version.

#### Scenario: High-frequency content does not alias
- **WHEN** audio containing a tone above 24kHz is resampled from a higher rate to 48kHz
- **THEN** that tone is attenuated, and no mirrored alias of it appears below 24kHz

#### Scenario: Resampler settings are pinned
- **WHEN** the resampling dependency is upgraded without an intentional change to resampling behaviour
- **THEN** the resampled output is unchanged, because quality parameters are specified explicitly rather than defaulted

### Requirement: Chunk audio independent of decode strategy
The samples making up a chunk MUST be determined solely by the track's audio and the chunk's requested offset. They MUST NOT vary with how the decoder reached that offset, including the precision of any seek operation or the amount of surrounding audio decoded.

#### Scenario: Seeked decode matches full decode
- **WHEN** a chunk is obtained by seeking to its offset and decoding forward
- **THEN** its samples are identical to the corresponding range obtained by decoding the entire file

#### Scenario: Coarse seek does not shift chunk content
- **WHEN** a seek on a variable-bitrate file without a seek index lands before or after the requested position
- **THEN** the chunk still begins at exactly the requested sample offset

#### Scenario: Chunk content independent of surrounding context
- **WHEN** the same audio appears at different offsets in two files
- **THEN** a chunk taken from that audio is identical in both cases

### Requirement: Front-end output stability
A change that is intended only to improve performance MUST NOT alter the log-mel spectrogram it produces. Performance work on the front-end MUST be verified against output captured from the previous implementation.

#### Scenario: Optimisation preserves output exactly
- **WHEN** the mel front-end is restructured for speed without an intended behavioural change
- **THEN** its output is bit-identical to output captured from the implementation it replaced

#### Scenario: Parallel execution preserves output
- **WHEN** a track's chunks have their spectrograms computed concurrently
- **THEN** the resulting embeddings and their ordering are identical to serial execution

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

### Requirement: Measured hardware configuration
Any claim that a hardware configuration or thread setting is faster MUST be supported by a recorded measurement against the alternative. Configuration defaults affecting ingest cost MUST record the measurement that justified them.

#### Scenario: Thread count justified by measurement
- **WHEN** the audio encoder's thread count is set to a particular value
- **THEN** the measurement comparing it against the alternatives is recorded alongside the setting

#### Scenario: Acceleration claim without evidence
- **WHEN** a hardware acceleration path cannot be shown to be faster than the CPU path by measurement
- **THEN** it MUST NOT be enabled by default, and the measured result MUST be recorded

### Requirement: Tagging embedding generation
For each track, ingest MUST compute a tagging embedding with a music-trained encoder (MuQ), in addition to the CLAP embedding. It MUST be computed from the same audio windows as the CLAP chunk embeddings, resampled to the encoder's input rate with a band-limiting filter whose quality parameters are fixed in the implementation. One 1024-dimensional vector MUST be stored per track: the mean of its window embeddings, scaled to unit length.

#### Scenario: Both embeddings produced
- **WHEN** a new track is successfully ingested
- **THEN** its CLAP chunk embeddings, its CLAP track-level embedding and its tagging embedding are all stored

#### Scenario: Same windows
- **WHEN** a track yields 8 chunks for CLAP
- **THEN** the tagging embedding is the mean over those same 8 windows

#### Scenario: Interrupted ingest
- **WHEN** ingest is interrupted while a track is in flight
- **THEN** either everything computed for that track in this run is stored or none of it is

### Requirement: Tagging embedding versioned independently
Every tagging embedding MUST record the version of the encoder and front end that produced it. This version MUST be separate from the CLAP `analyzer_version`, so that changing one encoder does not cause the other's embeddings to be recomputed. A change to window placement affects both and MUST increment both.

#### Scenario: Tagging encoder changes
- **WHEN** the tagging encoder's version is incremented and `curria ingest` is run
- **THEN** every tagging embedding is recomputed and no CLAP embedding is

### Requirement: Tagging embedding used only for tagging
The tagging embedding MUST be used only to train and apply the classifier. Semantic search, deduplication, track homogeneity, label separability and label candidate suggestions MUST continue to use CLAP embeddings, and their results MUST be unaffected by the presence or absence of tagging embeddings.

#### Scenario: Other features unaffected
- **WHEN** tagging embeddings are added to a library that already has CLAP embeddings
- **THEN** search rankings, duplicate reports, homogeneity scores, separability values and candidate suggestions are identical to those produced before

### Requirement: Missing tagging model reported before work begins
When an operation needs the tagging model file and it is not present, the operation MUST fail before processing any track, with an error naming the expected location and how to produce the file. Operations that do not need it MUST work without it.

#### Scenario: Ingest without the model file
- **WHEN** `curria ingest` has tagging embeddings to compute and the model file is absent
- **THEN** an error names the expected path and the script that creates it, and no track is processed

#### Scenario: Search without the model file
- **WHEN** `curria search` is run and the model file is absent
- **THEN** the search completes normally

### Requirement: Tagging embedding reproducible
A track's tagging embedding MUST NOT depend on the worker count, the scheduling order or which other tracks are processed. Where hardware acceleration prevents bit-identical output, embeddings of the same track under any configuration MUST have a cosine similarity of at least 0.9999. This tolerance MUST NOT apply to CLAP embeddings.

#### Scenario: Worker count does not matter
- **WHEN** the same library is ingested with `--jobs 1` and again with `--jobs 4`
- **THEN** each track's two tagging embeddings have a cosine similarity of at least 0.9999

#### Scenario: Acceleration unavailable
- **WHEN** hardware acceleration cannot load the tagging model
- **THEN** ingest continues on the CPU, reports that it did so, and produces embeddings within the same tolerance

### Requirement: Listen to every song again on request
A client MUST be able to request that every song be listened to again. From then on the ingest pass MUST treat each song whose listening embeddings were made before the request as needing them, until they are made again. Its old embeddings MUST stay in use until then. The request MUST survive a stopped update and a restart.

#### Scenario: Request then update
- **WHEN** every song has embeddings, a re-listen is requested, and the update runs
- **THEN** every song's embeddings from both listening models are made again

#### Scenario: Stopped partway
- **WHEN** the update is stopped after some songs are redone, and runs again later
- **THEN** only the songs not yet redone are listened to
