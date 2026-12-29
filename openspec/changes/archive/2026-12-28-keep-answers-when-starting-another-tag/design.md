# Design

## Context

Reproduced with a state test: `start_new_tag` replaces `tag_draft` whatever it holds. Answers live only in the draft until it is created or left. `leave_tag` saves them through `save_draft(AfterSaving::Leave)`, and the draft goes once the library has them. A failed save leaves the draft and its answers in place.

The tag screen already follows the draft, so it shows the empty tag as soon as another draft starts.

## Goals / Non-Goals

**Goals:**
- No way of starting a tag loses answers.

**Non-Goals:**
- Keeping a name or a description typed with no answers.
- Keeping a playlist chosen but not yet linked. Finish later does not keep it either.
- Saving answers as they are given.

## Decisions

### Save, then start
`AfterSaving` gains `StartAnother`. `start_new_tag` saves unsaved answers with it, and the empty draft starts when they are in the library.

- Alternative: start the empty draft at once and save behind it. A failed save would then have no draft to return the answers to.
- Alternative: ask whether to keep the answers. Finish later keeps them without asking, and a tag can be deleted.

### The rule is in the state
Every way in calls `start_new_tag`, so the + and the menu bar need no change of their own.

### A draft that is already being saved is left to finish
Starting another tag does nothing more then, as leaving does nothing. Saving takes a moment, and the user can press again.

## Risks / Trade-offs

- [The empty tag opens a moment late] → only while the answers are written, as with Finish later.
- [A tag with one or two answers appears that the user meant to drop] → the same as Finish later; it can be deleted.
