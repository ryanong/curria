## ADDED Requirements

### Requirement: Library section offers to measure every song again
The Library section MUST offer "Analyze all songs again…" and "Listen to all songs again…". Each MUST ask for confirmation, saying roughly how long it takes for the library's songs, before doing anything. Confirming MUST request it from the library and start an update; cancelling MUST change nothing.

#### Scenario: Confirmed
- **WHEN** the user chooses "Analyze all songs again…" and confirms
- **THEN** an update starts and analyzes every song

#### Scenario: Cancelled
- **WHEN** the user chooses "Listen to all songs again…" and cancels
- **THEN** no update starts and nothing is requested
