# Tasks

## 1. Runner

- [x] 1.1 Add `src/infra/migrations/` with a `Migration` (version, name, run) and a runner that records applied versions in `schema_migrations`, runs each pending one in its own transaction, and returns notices; verify with unit tests for "runs pending only", "skips recorded", "failed migration leaves nothing and names itself"
- [x] 1.2 Refuse a library with a recorded version this build does not know, before running anything; verify with a unit test that the library is unchanged and the error says it is from a newer curria
- [x] 1.3 Check versions are unique and ascending; verify with a test over `MIGRATIONS`

## 2. Move the existing steps

- [x] 2.1 Move the 24 current steps into one file each with timestamp versions in their current order, mark them as the idempotent baseline, drop `Owner`/`Step` and the old `run`, and move `table_exists` and helpers; verify `cargo test --workspace` and `cargo clippy --workspace --all-targets` pass
- [x] 2.2 Add an integration test: a library built by the old step list (songs, labels, a set) with no `schema_migrations` opens with its data and every migration recorded; verify it passes
- [x] 2.3 Open your real library with the app and verify it opens with its songs and sets, and `schema_migrations` holds every version

## 3. Integration

- [x] 3.1 Run `openspec validate versioned-migrations --strict` and verify it passes
