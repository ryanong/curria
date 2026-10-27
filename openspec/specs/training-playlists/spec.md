# training-playlists Specification

## Purpose
Define how playlists in the home library become labels: marking a playlist as a
training playlist, how its membership seeds and withdraws positive examples on
each sync, how conflicts with the user's own ratings are kept and reported, and
how a stale model is flagged when membership changes.

## Requirements
### Requirement: Marking a playlist as a training playlist
The user MUST be able to mark any playlist in the home's playlist tree, including smart playlists, as a training playlist. Marking a playlist MUST create a link between one label and that playlist's native home ID. The label name MUST default to the playlist name. Folders MUST NOT be markable.

#### Scenario: Mark a playlist
- **WHEN** the user marks the home playlist `Curria/flow` as a training playlist
- **THEN** a label `flow` is linked to that playlist, and the next sync seeds its members as examples of `flow`

#### Scenario: Folder refused
- **WHEN** the user marks a playlist folder
- **THEN** the request is refused with the reason that only playlists can be training playlists

### Requirement: One playlist per label
A label MUST be linked to at most one training playlist, and a playlist to at most one label.

#### Scenario: Label name collision
- **WHEN** the user marks a second playlist whose default label name is already linked to another playlist
- **THEN** the request is refused, naming the already-linked playlist, and the user can supply a different label name

### Requirement: Membership seeds positive examples
On each sync, every present track in a training playlist MUST hold a positive example of the playlist's label. A track with no row for the label MUST be seeded at the seed fit. A track holding an unrated suggestion for the label MUST be raised to the seed fit. A track already holding a positive fit MUST keep it.

#### Scenario: New member
- **WHEN** the DJ adds a track to `flow` in the home and sync runs
- **THEN** the track holds `flow` at the seed fit, recorded as a sync event

#### Scenario: Suggestion confirmed in the home
- **WHEN** a track holds an unrated `flow` suggestion and the DJ adds it to `flow` in the home
- **THEN** after sync it holds `flow` at the seed fit

#### Scenario: User rating kept
- **WHEN** a member of `flow` was rated 5 in Curria and sync runs
- **THEN** its fit stays 5

### Requirement: Leaving the playlist withdraws the positive example
When a track leaves a training playlist, sync MUST withdraw its positive example of that label, whoever set the fit. The withdrawal MUST be recorded in the label history, so a training set read as of an earlier time still includes the example. Negative fits MUST NOT be changed by membership.

#### Scenario: Member removed in the home
- **WHEN** the DJ removes a track from `flow` in the home and sync runs
- **THEN** the track no longer holds a positive `flow` example, and a training set as of before the sync still includes it

#### Scenario: Negative rating survives
- **WHEN** a track rated 1 for `flow` in Curria is not in the `flow` playlist
- **THEN** sync leaves its rating at 1, and it still trains as a negative example

### Requirement: Conflicting negative rating reported
A track that is a member of a training playlist while holding a negative fit for its label from a user rating MUST keep the user's rating, and sync MUST report it as a conflict so the DJ can remove it from the playlist in the home.

#### Scenario: Rejected track still in the playlist
- **WHEN** a member of `flow` holds a user rating of 2 for `flow`
- **THEN** its fit stays 2 and the sync report lists it under `flow` conflicts

### Requirement: Unmarking and losing a training playlist
Unmarking a training playlist MUST withdraw all positive examples its membership holds, as if every member had left, and remove the link. If a training playlist is deleted from the home, sync MUST do the same and report the label as orphaned. Renaming the playlist in the home MUST NOT rename the label.

#### Scenario: Playlist deleted in the home
- **WHEN** the `flow` playlist is deleted in Rekordbox and sync runs
- **THEN** `flow`'s positive examples are withdrawn and the report lists `flow` as orphaned

#### Scenario: Playlist renamed in the home
- **WHEN** the `flow` playlist is renamed `Flow ✓` in the home and sync runs
- **THEN** the label is still `flow` and its examples are unchanged

### Requirement: Linking a label that already has examples
When a playlist is marked with the name of a label that already holds positive examples outside the playlist, marking MUST be refused until the user chooses either to add those tracks to the playlist in the home or to withdraw their examples.

#### Scenario: Existing labels from a CSV
- **WHEN** label `flow` holds 30 positive examples from an earlier CSV and the user marks a `flow` playlist containing 20 of them
- **THEN** marking reports the 10 outside the playlist and waits for the user to choose add-to-playlist or withdraw

### Requirement: Changed training playlists flagged
The sync report MUST list each training playlist whose membership changed in that sync, with the counts of tracks added and removed. Training readiness MUST show, per label, whether its examples changed since the model in use was trained.

#### Scenario: Stale model flagged
- **WHEN** five tracks are added to `flow` in the home after the last training run and sync runs
- **THEN** the sync report lists `flow` with 5 added, and readiness marks `flow` as changed since training

