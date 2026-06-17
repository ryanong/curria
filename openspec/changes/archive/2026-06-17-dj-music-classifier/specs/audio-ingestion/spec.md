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
For each track, the system MUST extract 4 audio chunks at 25%, 40%, 55%, and 70% of the track's total duration. Each chunk is exactly 10 seconds long. Audio MUST be resampled to 48kHz mono before processing. Each chunk MUST be converted to a mel spectrogram and passed through the CLAP audio encoder. The 4 resulting 512-dimensional embeddings MUST be averaged into a single track embedding.

#### Scenario: Successful embedding generation
- **WHEN** a valid audio file is ingested
- **THEN** exactly 4 chunks are extracted at the specified positions, each chunk is 10 seconds, and a single 512-d embedding is stored in the database

#### Scenario: Track shorter than minimum duration
- **WHEN** a track is shorter than 40 seconds (cannot safely extract 4 non-overlapping 10-second chunks)
- **THEN** the system extracts as many non-overlapping chunks as possible from evenly-spaced positions, warns the user, and proceeds

### Requirement: Incremental ingest with skip-existing
The ingest pipeline MUST check the database before processing each file. Files with an existing embedding MUST be skipped unless a `--reprocess` flag is passed.

#### Scenario: Resumable ingest
- **WHEN** `curria ingest` is interrupted and re-run
- **THEN** already-embedded tracks are skipped and only unprocessed tracks are embedded

#### Scenario: Force reprocess
- **WHEN** `curria ingest --reprocess` is run
- **THEN** all tracks are re-embedded, overwriting existing embeddings

### Requirement: GPU acceleration support
The ingest command MUST detect and use available hardware acceleration. On Apple Silicon, the Metal backend SHALL be used. On systems with CUDA, the CUDA backend SHALL be used. It SHALL fall back to CPU if neither is available.

#### Scenario: Metal backend
- **WHEN** `curria ingest` is run on Apple Silicon
- **THEN** candle uses the Metal backend and embedding generation is significantly faster than CPU

### Requirement: Progress reporting
The ingest command MUST display a progress bar showing current track, tracks completed, tracks remaining, and estimated time remaining.

#### Scenario: Progress display
- **WHEN** `curria ingest` is running
- **THEN** a progress bar is displayed via `indicatif` showing real-time progress
