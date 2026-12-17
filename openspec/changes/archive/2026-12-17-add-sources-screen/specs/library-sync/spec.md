## ADDED Requirements

### Requirement: Changes to the home wait for approval
A client MUST be able to queue a change to the home instead of writing it. Queued changes MUST be kept until they are approved or discarded, including after the app is closed. Queuing MUST NOT change the home. Approving MUST check each change against the home as it is then, and MUST follow the same rules on write readiness and backup as any other write. A change that cannot be written MUST stay queued with the reason.

#### Scenario: Nothing written before approval
- **WHEN** a new playlist is queued and the user opens their DJ app
- **THEN** the playlist is not there

#### Scenario: Home busy
- **WHEN** the user approves a change while Rekordbox is running
- **THEN** nothing is written, and the change stays queued with the reason "Close Rekordbox"

#### Scenario: Target gone
- **WHEN** a queued change adds songs to a playlist that has since been deleted in the home
- **THEN** that change stays queued with the reason, and other approved changes are written

### Requirement: Create a playlist with its songs
The home adapter MUST be able to create a playlist together with its songs, in a given order, as one change. A song that is not in the home MUST be left out and reported.

#### Scenario: Songs in order
- **WHEN** a playlist with 14 songs is approved
- **THEN** the home has a new playlist with those 14 songs in the same order

#### Scenario: Song not in the home
- **WHEN** one of the 14 songs is absent from the home
- **THEN** the playlist has the other 13 in order, and the report names the one left out
