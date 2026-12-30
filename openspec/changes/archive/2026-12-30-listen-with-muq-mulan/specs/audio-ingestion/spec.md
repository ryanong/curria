# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Multi-chunk CLAP embedding generation`
- TO: `### Requirement: Multi-chunk embedding generation`

## ADDED Requirements

### Requirement: Each vector has its own use
The matching embedding MUST be used for search, sound tags, similar songs, homogeneity, label separability and suggestions. The tagging embedding MUST be used only to train and apply the classifier, which also reads the matching embedding.

#### Scenario: Similar songs
- **WHEN** songs are ranked by how alike they sound
- **THEN** only their matching embeddings are compared

### Requirement: Missing listening model reported before work begins
When an operation needs the listening model and its files are neither present nor downloadable, it MUST fail before processing any track, with an error saying that the model could not be downloaded. Operations that do not need the model MUST work without it.

#### Scenario: Update without the model
- **WHEN** an update has songs to listen to, the model files are absent and there is no network
- **THEN** an error says the listening model could not be downloaded, and no song is listened to

#### Scenario: Name search without the model
- **WHEN** the model files are absent and the user searches for a title
- **THEN** its name matches are listed

## MODIFIED Requirements

### Requirement: Multi-chunk embedding generation
For each track, the system MUST extract `clamp(floor(duration_secs / 45), 4, 16)` audio chunks, evenly spaced across the span from 5% to 95% of the track's total duration. Each chunk MUST be exactly 10 seconds long. `duration_secs` MUST be derived from the duration reported by the audio container; when the container reports no duration, the system MUST fall back to decoding the file in full to determine it.

The system MUST decode only the audio spans it embeds, rather than decoding a whole file and discarding the unused portion. Each chunk MUST be resampled to 24kHz mono, converted to a log-mel spectrogram and passed once through the listening model's audio encoder. That pass MUST give two vectors: a 512-dimensional matching embedding, comparable with text, and a 1024-dimensional tagging embedding, from the encoder's middle layers. Both MUST be stored for each chunk with its `chunk_index` and `offset_secs`. A track-level mean of each, scaled to unit length, MUST be derived from the chunks and stored alongside them.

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
- **THEN** one row per chunk is stored, each carrying both embeddings, `chunk_index` and `offset_secs`, and a derived track-level mean of each embedding is stored

#### Scenario: Track shorter than the minimum chunk span
- **WHEN** a track is too short to place 4 non-overlapping 10-second chunks within the 5%-95% span
- **THEN** the system extracts as many non-overlapping chunks as fit, warns the user, and proceeds

### Requirement: Incremental ingest with skip-existing
The ingest pipeline MUST check the database before processing each file. A file MUST be skipped when its embeddings are present at the current analyzer version. Where they are missing or at an older version, they MUST be computed without being asked. Recomputation MUST be resumable. An option MUST force recomputation regardless of version.

#### Scenario: Resumable ingest
- **WHEN** ingest is interrupted and re-run
- **THEN** tracks with embeddings at the current version are skipped, and only the others are listened to

#### Scenario: Analyzer version upgrade
- **WHEN** ingest is run after an upgrade that changed chunk placement, the mel front-end, or the encoder
- **THEN** all embeddings at the older analyzer version are recomputed automatically, the one-time cost is reported to the user before work begins, and the operation is resumable

#### Scenario: Force reprocess
- **WHEN** ingest is run with reprocessing forced
- **THEN** all tracks are re-embedded, overwriting existing embeddings

#### Scenario: Existing library gains tagging embeddings
- **WHEN** ingest is run on a library listened to with CLAP and MuQ
- **THEN** the number of tracks and the amount of audio to process are reported before work begins, and every track is listened to again

### Requirement: Concurrent track processing
The ingest pipeline MAY process multiple tracks concurrently. The number of tracks in flight MUST be bounded and user-configurable by the client, defaulting to a value derived from `std::thread::available_parallelism`. A failure on one track MUST NOT abort the run or affect the result of any other track. Because ONNX Runtime's inference call is not thread-safe, no encoder session may be executed by more than one thread at a time; the implementation MUST enforce this through the type system rather than by convention.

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

### Requirement: Band-limited resampling
Resampling to the model's 24kHz input rate MUST apply a band-limiting filter, so that content above the target Nyquist frequency is attenuated rather than aliased into the audible band. Resampler quality parameters MUST be fixed in the implementation rather than inherited from library defaults, and MUST be treated as part of the analyzer version.

#### Scenario: High-frequency content does not alias
- **WHEN** audio containing a tone above 12kHz is resampled from a higher rate to 24kHz
- **THEN** that tone is attenuated, and no mirrored alias of it appears below 12kHz

#### Scenario: Resampler settings are pinned
- **WHEN** the resampling dependency is upgraded without an intentional change to resampling behaviour
- **THEN** the resampled output is unchanged, because quality parameters are specified explicitly rather than defaulted

### Requirement: Front-end output stability
A change that is intended only to improve performance MUST NOT alter the log-mel spectrogram it produces. Performance work on the front-end MUST be verified against output captured from the previous implementation.

#### Scenario: Optimisation preserves output exactly
- **WHEN** the mel front-end is restructured for speed without an intended behavioural change
- **THEN** its output is bit-identical to output captured from the implementation it replaced

#### Scenario: Parallel execution preserves output
- **WHEN** a track's chunks have their spectrograms computed concurrently
- **THEN** the resulting spectrograms and their ordering are identical to serial execution

### Requirement: Stored embeddings independent of concurrency
Stored embeddings MUST be a function of the track alone, never of the worker count, the scheduling order, or which worker processed the track. For any given track, chunk offsets and chunk indices MUST be identical under any worker count. Because hardware acceleration prevents bit-identical output, embeddings of the same track under any configuration MUST have a cosine similarity of at least 0.9999.

#### Scenario: Identical embeddings across worker counts
- **WHEN** the same library is ingested with one worker and again with four
- **THEN** every chunk offset and chunk index is identical between the two runs, and each pair of embeddings has a cosine similarity of at least 0.9999

#### Scenario: Analyzer version unchanged
- **WHEN** only the worker count changes
- **THEN** the analyzer version stays the same, no embedding is recomputed and trained models remain valid

#### Scenario: Acceleration unavailable
- **WHEN** hardware acceleration cannot load the listening model
- **THEN** ingest continues on the CPU, reports that it did so, and produces embeddings within the same tolerance

#### Scenario: Chunk ordering preserved
- **WHEN** a track is ingested concurrently with others
- **THEN** its chunk rows carry `chunk_index` values ascending with `offset_secs`, matching the serial ordering

### Requirement: Listen to every song again on request
A client MUST be able to request that every song be listened to again. From then on the ingest pass MUST treat each song whose listening embeddings were made before the request as needing them, until they are made again. Its old embeddings MUST stay in use until then. The request MUST survive a stopped update and a restart.

#### Scenario: Request then update
- **WHEN** every song has embeddings, a re-listen is requested, and the update runs
- **THEN** every song's embeddings are made again

#### Scenario: Stopped partway
- **WHEN** the update is stopped after some songs are redone, and runs again later
- **THEN** only the songs not yet redone are listened to

## REMOVED Requirements

### Requirement: Tagging embedding generation
**Reason**: The listening model gives the tagging embedding in the same pass as the matching one.
**Migration**: See Multi-chunk embedding generation; the next update listens to every track again.

### Requirement: Tagging embedding versioned independently
**Reason**: One model gives both embeddings, so one analyzer version covers them.
**Migration**: See Analyzer version tracking.

### Requirement: Tagging embedding used only for tagging
**Reason**: It spoke of CLAP embeddings, which are gone.
**Migration**: See Each vector has its own use.

### Requirement: Missing tagging model reported before work begins
**Reason**: There is no separate tagging model, and the files are downloaded rather than made by a script.
**Migration**: See Missing listening model reported before work begins.

### Requirement: Tagging embedding reproducible
**Reason**: The same tolerance now covers every embedding.
**Migration**: See Stored embeddings independent of concurrency.
