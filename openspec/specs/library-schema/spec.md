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

### Requirement: Refuse a newer library
Opening a library that has recorded a migration this build does not know MUST fail with a message saying the library was written by a newer curria, and MUST NOT change the library.

#### Scenario: Older build
- **WHEN** a library has recorded a migration unknown to this build
- **THEN** opening fails with that message and the library is unchanged

### Requirement: New libraries from the schema file
Opening a database that has no tables MUST create the library from the committed schema file in one transaction and record the squash point and every migration added since as applied, without running those migrations. If loading fails, the database MUST be left with no tables and the open MUST fail.

#### Scenario: Fresh library
- **WHEN** the user opens a path with no database yet
- **THEN** the library has the schema file's structure and every migration is recorded, and no migration ran

### Requirement: Libraries from before the squash
A library that has recorded every migration from before the squash MUST open as being at the squash point and then run the migrations added since. A library with tables that has recorded none or only some of those migrations MUST fail to open with a message saying it is from before the squash, and MUST NOT be changed.

#### Scenario: Owner's library
- **WHEN** the user opens a library that recorded every migration up to the squash
- **THEN** it opens with all its data, and only migrations added since the squash run

#### Scenario: Partly migrated library
- **WHEN** a library has recorded only some of the migrations from before the squash
- **THEN** opening fails with that message and the library is unchanged

### Requirement: The schema file matches the migrations
The schema file MUST describe exactly the structure produced by applying every migration added since the squash to the library as it stood at the squash: the same tables, columns, indexes, triggers and views. The build's tests MUST fail when it does not, and say how to regenerate it.

#### Scenario: Migration added without regenerating
- **WHEN** a migration is added and the schema file is not regenerated
- **THEN** the tests fail, naming the command that rewrites the file

#### Scenario: New and upgraded libraries agree
- **WHEN** one library is created from the schema file and another is upgraded from the squash point
- **THEN** both have the same structure and the same recorded migrations
