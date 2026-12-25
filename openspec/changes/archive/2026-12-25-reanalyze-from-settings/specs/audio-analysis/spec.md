## ADDED Requirements

### Requirement: Analyze every song again on request
A client MUST be able to request that every song be analyzed again. From then on the analysis pass MUST treat each song whose features or intensity were measured before the request as needing analysis, until it is measured again. Its old results MUST stay in use until then. The request MUST survive a stopped update and a restart.

#### Scenario: Request then update
- **WHEN** every song is analyzed, a re-analysis is requested, and the update runs
- **THEN** every song's features and intensity are measured again

#### Scenario: Stopped partway
- **WHEN** the update is stopped after half the songs are measured again, and runs again later
- **THEN** only the other half are measured
