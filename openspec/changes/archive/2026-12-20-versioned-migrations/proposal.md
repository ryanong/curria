## Why

Every schema step re-runs each time a library opens, so each one has to be written to be harmless on a second run. One-time changes like renaming a table don't fit, and the rule that a step is never edited is only a comment.

## What Changes

- Each schema change becomes a migration with a version, run once and recorded in the database.
- Opening a library runs only the migrations it has not recorded, in version order, each in its own transaction.
- A library from before this change runs today's steps once more (they are safe to re-run) and records them as applied.
- A library recorded with a migration this build does not know is refused with a clear message, instead of being opened by an older build.
- Migrations live one per file, so the list only grows by adding files.

## Capabilities

### New Capabilities
- `library-schema`: how a library database's schema is brought up to date when it opens.

### Modified Capabilities

## Impact

- `src/infra/migrations.rs` splits into `src/infra/migrations/` (runner plus one file per migration); `src/infra/db.rs` keeps calling the runner.
- `src/lab/repository.rs` imports `table_exists` from its new place.
- New `schema_migrations` table in every library.
- No change to the app or its data.
