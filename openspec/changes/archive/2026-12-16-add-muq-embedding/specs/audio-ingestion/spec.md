## ADDED Requirements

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

## MODIFIED Requirements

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
