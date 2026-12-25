# Proposal

## Why

The schema exists only as 32 migrations, so knowing what a table looks like means replaying them. Nobody else uses curria yet, so this is the cheapest moment to do what Rails does: squash the history into one committed schema file that is the current picture of the database and is what new libraries are built from.

## What Changes

- A committed `src/infra/schema.sql` holds the structure of the current library: every table, index, trigger and view, in a stable order.
- **BREAKING** The 32 existing migrations are deleted. A library that has recorded all of them (the owner's own library) opens as being at the squash point. A library from before versioned migrations, or one that recorded only some of them, is refused with a message saying it is from before the squash.
- A brand-new library (a database with no tables) is created by loading `schema.sql` in one transaction and recording the squash point and every migration added since as applied.
- New migrations work as now, for existing libraries. Adding one means regenerating `schema.sql`: a test applies every migration since the squash to the frozen squash-point structure, compares with `schema.sql`, fails when they differ, and rewrites the file under `UPDATE_SCHEMA=1`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `library-schema`: new libraries come from the schema file; pre-squash migrations are gone; libraries from before versioned migrations are no longer upgraded.

## Impact

- `src/infra/migrations/`: 32 migration files deleted, the list emptied, the squash point and the load added. `helpers.rs` deleted if nothing uses it.
- New `src/infra/schema.sql` (embedded) and a frozen test fixture of the squash-point structure.
- Tests of individual old migrations go with them.
- `CLAUDE.md` migrations gotcha updated.
- The owner's library opens unchanged; checked before the old migrations are deleted.
