# Tasks

## 1. Capture the schema before squashing

- [x] 1.1 A function that dumps a connection's structure as SQL in the stable order in design.md; unit test: two dumps of the same database are identical.
- [x] 1.2 Generate `src/infra/schema.sql` and `src/infra/migrations/squash_point.sql` from an empty database run through all 32 migrations.
- [x] 1.3 Dump a copy of the owner's library and compare with `schema.sql`; record the result here. Stop if columns, indexes or triggers differ.
  - 2026-12-25: same tables, columns, indexes and triggers; all 32 versions recorded. Only `sets`, `set_sections` and `set_songs` differ in stored text (quoted names and spacing left by the rename from journeys).

## 2. Squash

- [x] 2.1 Delete the 32 migration files, their tests and `helpers.rs` if unused; `MIGRATIONS` becomes empty; add `SQUASHED`; `cargo build` passes.
- [x] 2.2 Load the embedded schema for a database with no tables, recording the squashed versions, in one transaction; test: a new library has the schema's structure and every squashed version recorded.
- [x] 2.3 Open a library with every squashed version recorded as at the squash point; test: a copy-style fixture built from `squash_point.sql` with the versions recorded opens and keeps a row it held.
- [x] 2.4 Refuse a library with tables and missing squashed versions, unchanged; tests: a library with tables and no `schema_migrations`, and one with half the versions.
- [x] 2.5 Test that a failed load leaves the database with no tables.
- [x] 2.6 Existing tests for running a pending migration once, failure rollback and refusing a newer library still pass (rewritten against fake migrations where they used real ones).
  - Also removed the integration tests of pre-versioned upgrades and old conversions: `tests/schema.rs` and tests in `integration_tests.rs`, `intensity.rs`, `library_sync.rs`, `muq_embeddings.rs`, `sets.rs`, `live_training.rs`.

## 3. Keeping it in step

- [x] 3.1 The out-of-date test with the `UPDATE_SCHEMA=1` rewrite; it passes, and fails with the message after a fake migration adding a column is registered in a scratch run (then removed).
  - Checked by adding a stray table to `schema.sql` by hand: the test failed with the message, and `UPDATE_SCHEMA=1` restored the file byte for byte.
- [x] 3.2 Update the CLAUDE.md migrations gotcha: one file per migration, registered in `mod.rs`, then `UPDATE_SCHEMA=1 cargo test --lib schema_file` and commit `schema.sql`.

## 4. Finish

- [x] 4.1 `cargo test --workspace` with default features and with `--features=rekordbox,traktor` passes.
- [x] 4.2 The app opens a copy of the owner's library and a brand-new library (screenshot of each at 960×600).
  - Copy of the owner's library: 1,015 songs and its tags. New library: the welcome screen; 31 tables and 32 recorded versions.
