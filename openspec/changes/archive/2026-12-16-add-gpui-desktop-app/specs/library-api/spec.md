## ADDED Requirements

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
