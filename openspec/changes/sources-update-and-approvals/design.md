## Context

`state/update_steps.rs` runs the steps; `state/approvals.rs` and `waiting_changes.rs` hold home changes for approval (`library-sync`: changes wait for approval). `review-import-tags` planned writing differing file genres to the home during sync.

## Goals / Non-Goals

**Goals:** one place on Sources to see the update, waiting changes and problems.

**Non-Goals:** watched folders beside the home; scheduling updates.

## Decisions

- **Updates stop before writing.** Genre differences found by sync become waiting changes like playlist creation, so every home write goes through approval and backup. Alternative: write during sync after a backup — rejected by the user.
- **One write action** applies all non-skipped changes in one home transaction (one backup), reporting each change's outcome.
- **First launch** reuses `choose_home.rs` detection, shown in Library's empty state.

## Risks / Trade-offs

- [Waiting list grows if the user never writes] → the sidebar Sources item shows the waiting count.
- [Conflicts with `review-import-tags` task 3.4] → that task is amended to queue changes rather than write.
