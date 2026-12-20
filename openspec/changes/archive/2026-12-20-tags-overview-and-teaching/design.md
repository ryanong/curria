## Context

`state/tag_draft.rs` and `new_tag_screen.rs` already implement teach-by-description with a side panel (`teach_aside.rs`); `state/teach_key.rs` maps Y/P/N. Readiness (`label-readiness`) gives the Yes count needed; `tag_standing.rs` gives the overview status.

## Goals / Non-Goals

**Goals:** answer in the list, same layout as every other song list.

**Non-Goals:** changing readiness rules; the ten-song Teach run (`teach-screen`) stays and is reached from a tag's Teach button.

## Decisions

- **Keys 1/2/3 instead of Y/P/N** in lists, matching import review and New songs; Y/P/N stay in the Teach run.
- **Counter follows per-tag readiness.** Before a tag can be tested, show the readiness bar's starting number; once tested, use the number its learning curve gives. Same as the existing `Progress while teaching` requirement — no spec change.
- **Rename/delete rewrite genres** through the genre-write queue from `review-import-tags`, so files and the DJ app follow.

## Risks / Trade-offs

- [Rename collides with a sound tag name] → refuse, as `add-sound-tags` requires names to be unique across both kinds.
