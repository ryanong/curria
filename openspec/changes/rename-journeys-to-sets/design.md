## Context

Journeys live in `src/journeys` with SQLite tables created in `src/infra/migrations.rs`, and the GUI has many `journey_*` views.

## Goals / Non-Goals

**Goals:** the user never reads "journey"; the code uses the user's word.

**Non-Goals:** renaming the `journeys` spec capability folder (archive history keeps it); any behaviour change.

## Decisions

- **Rename code, keep tables.** Rust modules, types and functions become `set`/`sets`; the SQL tables keep their names, wrapped by the repository. Alternative: a table-rename migration — rejected, it risks user data for no visible gain.
- **Rename in one commit per crate** so `git log --follow` keeps history readable.

## Risks / Trade-offs

- [Mixed vocabulary while other changes are in flight] → do this rename before `set-editor-suggestions` and update `review-import-tags` text when either lands.
