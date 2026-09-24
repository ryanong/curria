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
The ingest pipeline MUST check the database before processing each file. Files with an existing embedding at the current `analyzer_version` MUST be skipped. Files with embeddings at an older `analyzer_version` MUST be recomputed without requiring a flag. Recomputation MUST be resumable. A `--reprocess` flag MUST force recomputation regardless of version.

#### Scenario: Resumable ingest
- **WHEN** `curria ingest` is interrupted and re-run
- **THEN** tracks already embedded at the current analyzer version are skipped and only unprocessed tracks are embedded

#### Scenario: Analyzer version upgrade
- **WHEN** `curria ingest` is run after an upgrade that changed chunk placement, the mel front-end, or the encoder
- **THEN** all embeddings at the older analyzer version are recomputed automatically, the one-time cost is reported to the user before work begins, and the operation is resumable

#### Scenario: Force reprocess
- **WHEN** `curria ingest --reprocess` is run
- **THEN** all tracks are re-embedded, overwriting existing embeddings

### Requirement: Progress reporting
The ingest command MUST display a progress bar showing current track, tracks completed, tracks remaining, and estimated time remaining. Because per-track cost varies with duration, progress and time estimation MUST be weighted by total audio duration rather than track count.

#### Scenario: Progress display
- **WHEN** `curria ingest` is running
- **THEN** a progress bar is displayed via `indicatif` showing real-time progress

#### Scenario: Duration-weighted estimation
- **WHEN** a library contains a mix of 2-minute and 70-minute tracks
- **THEN** the estimated time remaining reflects remaining audio duration, not remaining track count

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

### Requirement: Measured hardware configuration
Any claim that a hardware configuration or thread setting is faster MUST be supported by a recorded measurement against the alternative. Configuration defaults affecting ingest cost MUST record the measurement that justified them.

#### Scenario: Thread count justified by measurement
- **WHEN** the audio encoder's thread count is set to a particular value
- **THEN** the measurement comparing it against the alternatives is recorded alongside the setting

#### Scenario: Acceleration claim without evidence
- **WHEN** a hardware acceleration path cannot be shown to be faster than the CPU path by measurement
- **THEN** it MUST NOT be enabled by default, and the measured result MUST be recorded

