## ADDED Requirements

### Requirement: How many are left to confirm
The header MUST say how many new songs are still to confirm, how many of all of them are confirmed, and which library they came from and when.

#### Scenario: Partly confirmed
- **WHEN** 3 of 12 new songs from Apple Music are confirmed
- **THEN** the header reads "9 to confirm" with "3 of 12 confirmed · added from Apple Music" and when

### Requirement: Confirm all guesses
The user MUST be able to confirm every new song's filled-in tags at once. It MUST count as the user confirming each song, and MUST NOT touch songs they skipped or changed.

#### Scenario: Confirm all
- **WHEN** 9 songs are left, and the user changed one of them
- **THEN** the other 8 are confirmed as filled in, and the changed one is confirmed with the user's change
