# Design

## Context

`migrations::run` creates `schema_migrations`, reads applied versions, refuses unknown ones, and applies the rest each in its own transaction. Thirty-two migrations exist, the last `202612250001`. Migrations only copy data while rebuilding tables, so an empty migrated library holds no rows except `schema_migrations`. The only real library is the owner's, at every migration.

## Goals / Non-Goals

**Goals:**
- One readable, current schema file, kept in step by the tests, that builds new libraries.
- The owner's library keeps opening with no change to its data.

**Non-Goals:**
- Upgrading libraries from before versioned migrations or partly migrated ones.
- Seed data. There is none.

## Decisions

**Squash point.** `SQUASHED_THROUGH = 202612250001` and the list `SQUASHED: &[i64]` of the 32 versions, kept so old records are recognised. On open, after reading applied versions:
- no tables at all → load the schema (below);
- applied versions include every squashed version → at the squash point; squashed versions count as known, so "newer curria" is not raised for them;
- tables but some squashed version missing → refuse: "This library is from before curria's schema was squashed and can't be opened by this version."
Then pending migrations in `MIGRATIONS` (empty today) run as now.

**Dump format: SQL from `sqlite_master`.** `sql` of every object whose name does not start with `sqlite_`, ordered by type (table, index, trigger, view) then name, each ending `;`. Plain SQL loads with `execute_batch` and reads in any SQLite tool. SQLite keeps each `CREATE` as written, including `ALTER TABLE ... ADD COLUMN` appends, so the text is faithful rather than pretty. Alternative: a structured dump from `PRAGMA table_info`; loses CHECK clauses and trigger bodies.

**Loading a new library.** In one transaction: `execute_batch(SCHEMA)`, then record every squashed version and every version in `MIGRATIONS`. Recording the squashed versions means new and old libraries take the same branch from then on.

**Where things live.** `src/infra/schema.sql`, embedded with `include_str!`. A frozen copy of the squash-point structure, `src/infra/migrations/squash_point.sql`, used only by tests.

**Keeping it in step.** A test loads `squash_point.sql`, applies every migration in `MIGRATIONS`, dumps, and compares with `schema.sql`; on mismatch it rewrites the file when `UPDATE_SCHEMA=1`, otherwise fails with `schema.sql is out of date: run UPDATE_SCHEMA=1 cargo test --lib schema_file`. Today both files are identical.

**Order of work.** Generate both SQL files from the current migrations and confirm the owner's library (a copy) dumps identically before deleting any migration. If it differs, stop and report.

## Risks / Trade-offs

- [The owner's library was first created before versioned migrations, so its stored `CREATE` text may differ from a fresh migration run] → Compared on a copy before deleting; differences in text only (same columns) are acceptable, a structural difference stops the change.
- [Deleting migration tests loses coverage of the conversions they did] → Those conversions can no longer run; nothing to cover.
