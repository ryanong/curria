## Context

`src/infra/migrations.rs` holds 24 idempotent `Step`s run on every open by `Db::open`. One step (`rename_journey_tables`) is already only safe because it checks for the old table first. Several changes are in flight at once and may each add a migration.

## Goals / Non-Goals

**Goals:** run-once migrations, a recorded schema version, append-only by construction.

**Non-Goals:** down migrations or rollback; a CLI to run migrations (the CLI is being deprecated); a generated schema dump.

## Decisions

- **Versions are timestamps** (`YYYYMMDDHHMM`), as in Rails. Parallel changes adding migrations won't collide on the next integer. Alternative: sequential integers — rejected for that reason.
- **One file per migration** in `src/infra/migrations/`, named `<version>_<name>.rs`, listed in a `MIGRATIONS` array. The runner checks at startup (and in a test) that versions are unique and ascending, so an out-of-order or duplicate entry fails loudly.
- **`schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT)`**, as in Rails. Each migration runs with its record in one transaction.
- **Baseline by re-running.** Today's 24 steps become the first 24 migrations, unchanged. They are idempotent, so a library from before this change simply runs them all once, whatever state it is in, and records them. No detection of "which steps had already run" is needed. Alternative: mark them applied without running — rejected, a library that missed a recent step would never get it.
- **New migrations need not be idempotent.** Only the 24 baseline ones must stay so; a comment marks the boundary.
- **Notices kept.** Migrations still return user-facing notices, as `drop_legacy_embeddings` and `convert_legacy_labels` do today.
- **Unknown recorded version → error** before running anything, so an older build never touches a newer library.
- **"Never edit" enforcement** stays a review rule plus the file-per-migration layout; Rust functions can't be checksummed meaningfully. A `git diff` on an existing migration file is the signal.

## Risks / Trade-offs

- [A baseline step isn't truly idempotent] → each already runs on every open today, so they are proven re-runnable; the old-library test covers it.
- [Transactions around `ALTER TABLE`/`PRAGMA`] → SQLite allows DDL in transactions; `PRAGMA foreign_keys` cannot change inside one, so any migration needing it is flagged in its file (none of the 24 do).

## Migration Plan

Ship as one change; first open of each library writes `schema_migrations`. Rolling back to an older build is refused by that build only if it already has this change; builds from before it ignore the table.
