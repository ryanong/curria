# library-schema Specification

## Purpose

How a library database's schema is brought up to date when curria opens it, so every library ends on the same schema without losing data.

## Requirements

### Requirement: Run each migration once
Opening a library MUST apply, in version order, every migration the library has not recorded, and record each one as it applies. A migration already recorded MUST NOT run again. A migration that fails MUST leave the library as it was before that migration and stop the open with an error naming it.

#### Scenario: New migration
- **WHEN** a library has recorded every migration but the newest, and the user opens it
- **THEN** only the newest migration runs and is recorded

#### Scenario: Up to date
- **WHEN** a library has recorded every migration and the user opens it
- **THEN** no migration runs

#### Scenario: Failure
- **WHEN** a migration fails partway
- **THEN** the library holds none of that migration's changes and the open fails naming the migration

### Requirement: Libraries from before versioned migrations
A library created before migrations were recorded MUST open with all its data and end on the current schema, with every migration recorded.

#### Scenario: Old library
- **WHEN** the user opens a library saved before this change, holding songs, labels and sets
- **THEN** it opens with the same songs, labels and sets, and every migration is recorded

### Requirement: Refuse a newer library
Opening a library that has recorded a migration this build does not know MUST fail with a message saying the library was written by a newer curria, and MUST NOT change the library.

#### Scenario: Older build
- **WHEN** a library has recorded a migration unknown to this build
- **THEN** opening fails with that message and the library is unchanged
