# Proposal

## Why

Starting another tag while one is being taught discards that tag and every answer given for it, without a word. Finish later and Esc keep the answers; the + in the sidebar and ⇧⌘N do not.

## What Changes

- Starting another tag first saves the answers of the tag being taught, as Finish later does, and then opens the empty one.
- If the unfinished tag cannot be saved, because another tag has taken its name or saving fails, it stays open with its answers, and the app says why.
- With no answers to save, the empty tag opens at once, as today.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `tags-screen`: starting another tag keeps the answers of the one being taught.

## Impact

- `curria-gui`: `state/creating_tag.rs` and `state/tag_draft.rs`. No change to the screens or the library.
