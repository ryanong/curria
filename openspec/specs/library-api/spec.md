# library-api Specification

## Purpose
Define what any client of the library crate can rely on: every operation is
callable without the CLI, returns typed results and errors, reports progress,
can be cancelled, and can run beside another client on the same database.

## Requirements
### Requirement: Use cases are invocable without the CLI
Every operation the CLI offers — import, ingest, analyze, train, classify, readiness, search, list and dedup — MUST be callable through the library crate's public API by a client that does not use the CLI's argument parsing. Each operation MUST return a typed result describing what it did, from which the CLI renders its output.

#### Scenario: A non-CLI client trains a model
- **WHEN** a client opens a library and invokes training through the library API
- **THEN** it receives a result carrying the per-label verdicts, thresholds and training summary, with no command-line parsing involved

#### Scenario: CLI output is rendered from the returned result
- **WHEN** `curria train` is run
- **THEN** the report printed is derived from the result returned by the library, and matches the report printed before this change

### Requirement: The library does not write to the terminal
Library code MUST NOT write to stdout or stderr. Warnings that are currently printed mid-operation (missing embeddings, missing features, skipped files) MUST be returned in the operation's result or delivered through its progress reporter.

#### Scenario: Warnings reach the caller
- **WHEN** training runs and some labeled tracks have no computed features
- **THEN** the missing-feature count is present in the returned result, and nothing is printed by the library itself

### Requirement: Long-running operations report progress and can be cancelled
Ingest, analyze and train MUST accept a progress reporter through which they report units of work completed and warnings as they occur, and MUST check it for cancellation between units of work. A cancelled operation MUST stop without leaving a partially written track: every track either has its complete result persisted or none of it.

#### Scenario: Progress is reported per track
- **WHEN** ingest runs over ten tracks with a progress reporter
- **THEN** the reporter observes progress advancing as each track completes

#### Scenario: Cancellation mid-ingest
- **WHEN** cancellation is requested while ingest is running
- **THEN** ingest stops after the tracks in flight, every persisted track has its complete set of chunk embeddings, and a later ingest resumes with the remaining tracks

### Requirement: Errors are typed
Failures a client can act on MUST be distinguishable by type rather than by message text. At minimum: no trained model exists; the stored model is incompatible with the current analyzer version or feature layout; no labeled tracks are available for training.

#### Scenario: Incompatible model
- **WHEN** classification is invoked against a model trained under a different analyzer version
- **THEN** the error returned identifies the incompatibility and both versions as data, so a client can offer to re-ingest and retrain

### Requirement: Tag-derived metadata cannot reach the classifier
The types through which the embedding, feature and modeling code receive tracks MUST NOT carry tag-derived metadata (title, artist, tag BPM, tag key, genre, rating and similar). Only the track's identity, file path and duration MUST be available to them.

#### Scenario: Training inputs
- **WHEN** training data is assembled for the classifier
- **THEN** each example is built from a track identity, its embedding and its computed features, and no tag-derived field is reachable from the type it is built from

### Requirement: Concurrent libraries wait for each other's writes
Two `Library` instances open on the same database MUST be able to write without either failing immediately because the other holds the write lock. A write MUST wait a bounded time for the lock, and MUST return an error only if the lock is still held after that time.

#### Scenario: Label while ingest writes
- **WHEN** one library is persisting ingest results and a second library on the same database labels a track
- **THEN** the label is persisted once the ingest write commits, and no busy error is returned

#### Scenario: Lock held past the timeout
- **WHEN** a write lock is held longer than the busy timeout
- **THEN** the waiting write returns an error instead of hanging indefinitely

### Requirement: Search can reuse a loaded text encoder
A client MUST be able to run a search with a text encoder it has already loaded, so repeated searches do not reload the encoder. Searching this way MUST rank results exactly as a search that loads its own encoder does.

#### Scenario: Repeated searches share one encoder
- **WHEN** a client loads a text encoder once and runs two searches with it
- **THEN** both searches return ranked results, and the encoder is loaded only once
