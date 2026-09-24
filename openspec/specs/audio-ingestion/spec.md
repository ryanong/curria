## ADDED Requirements

### Requirement: Multi-format audio loading
The system MUST load audio files in MP3, WAV, AIFF, and FLAC formats using the `symphonia` crate. AAC/M4A files MUST attempt decoding and fail gracefully with a user-visible warning if unsupported.

#### Scenario: Load supported audio format
- **WHEN** `curria ingest` is run on a directory containing MP3, WAV, AIFF, or FLAC files
- **THEN** each file is decoded successfully and proceeds to embedding generation

#### Scenario: Unsupported audio format
- **WHEN** `curria ingest` encounters an AAC/M4A file
- **THEN** a warning is printed to stderr, the file is skipped, and ingestion continues with the remaining files

### Requirement: Multi-chunk CLAP embedding generation
For each track, the system MUST extract `clamp(floor(duration_secs / 45), 4, 16)` audio chunks, evenly spaced across the span from 5% to 95% of the track's total duration. Each chunk MUST be exactly 10 seconds long. Audio MUST be resampled to 48kHz mono before processing. Each chunk MUST be converted to a log-mel spectrogram and passed through the CLAP audio encoder. Each resulting 512-dimensional chunk embedding MUST be stored individually with its `chunk_index` and `offset_secs`. A track-level mean embedding MUST be derived from the chunk embeddings and stored alongside them.

#### Scenario: Chunk count derived from duration
- **WHEN** a track of 369 seconds is ingested
- **THEN** exactly 8 chunks are extracted (`floor(369/45) = 8`), evenly spaced between 5% and 95% of duration, each 10 seconds long

#### Scenario: Minimum chunk count for short tracks
- **WHEN** a track of 150 seconds is ingested (`floor(150/45) = 3`, below the minimum)
- **THEN** exactly 4 chunks are extracted, evenly spaced between 5% and 95% of duration

#### Scenario: Maximum chunk count for long tracks
- **WHEN** a track of 4294 seconds is ingested (`floor(4294/45) = 95`, above the maximum)
- **THEN** exactly 16 chunks are extracted, evenly spaced between 5% and 95% of duration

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

### Requirement: GPU acceleration support
The ingest command MUST detect and use available hardware acceleration. On Apple Silicon, the Metal backend SHALL be used. On systems with CUDA, the CUDA backend SHALL be used. It SHALL fall back to CPU if neither is available.

#### Scenario: Metal backend
- **WHEN** `curria ingest` is run on Apple Silicon
- **THEN** candle uses the Metal backend and embedding generation is significantly faster than CPU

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
