# library-backup Specification

## Purpose

Lets the user keep copies of the library, return to one, and start again with an empty library, without ever writing to their DJ app or Music.

## Requirements

### Requirement: Back up the library
The user MUST be able to back up the library at any time. A backup MUST hold every change made before it, and MUST be taken while the app keeps running. Backups MUST be kept in the backups folder beside the library.

#### Scenario: Back up now
- **WHEN** the user chooses Back up now just after labelling a song
- **THEN** a new backup appears in the list, and it holds that label

### Requirement: Backups are listed and pruned
Settings MUST list the backups, newest first, with when each was made and its size. Only the newest 10 MUST be kept; older ones MUST be deleted when a new one is made.

#### Scenario: Eleventh backup
- **WHEN** 10 backups exist and the user backs up again
- **THEN** the oldest is deleted and 10 remain

### Requirement: Restore a backup
The user MUST be able to restore a listed backup after confirming. Before restoring, the app MUST back up the current library. After restoring, the app MUST show the restored library without being restarted. Restoring MUST NOT start while a job runs.

#### Scenario: Restore
- **WHEN** the user restores yesterday's backup and confirms
- **THEN** the current library is backed up first, and the app shows yesterday's songs, tags and sets

#### Scenario: Job running
- **WHEN** an update is running and the user chooses Restore
- **THEN** the app says to wait for the update to finish, and nothing is restored

### Requirement: Delete the library
The user MUST be able to delete the library after confirming. Before deleting, the app MUST back it up. After deleting, the app MUST open on the welcome screen with an empty library. Deleting MUST NOT start while a job runs, and MUST NOT touch the DJ app, Music, preferences or model files.

#### Scenario: Delete
- **WHEN** the user deletes the library and confirms
- **THEN** a backup is made, and the app shows the welcome screen with no songs

#### Scenario: Cancel
- **WHEN** the user chooses Delete library and then cancels
- **THEN** nothing is changed

### Requirement: Backup failures are reported
When a backup, restore or delete fails, the app MUST say why and MUST leave the current library as it was.

#### Scenario: Disk full
- **WHEN** the disk is full and the user restores a backup
- **THEN** the safety backup fails, the app says the disk is full, and the current library is unchanged
