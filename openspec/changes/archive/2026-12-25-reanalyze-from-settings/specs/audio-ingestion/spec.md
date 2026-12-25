## ADDED Requirements

### Requirement: Listen to every song again on request
A client MUST be able to request that every song be listened to again. From then on the ingest pass MUST treat each song whose listening embeddings were made before the request as needing them, until they are made again. Its old embeddings MUST stay in use until then. The request MUST survive a stopped update and a restart.

#### Scenario: Request then update
- **WHEN** every song has embeddings, a re-listen is requested, and the update runs
- **THEN** every song's embeddings from both listening models are made again

#### Scenario: Stopped partway
- **WHEN** the update is stopped after some songs are redone, and runs again later
- **THEN** only the songs not yet redone are listened to
