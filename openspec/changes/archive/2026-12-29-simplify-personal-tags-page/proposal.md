# Proposal

## Why

The personal tags page is hard to use. Four tags do not fit in the default window, clicking one only fills a panel that repeats its row, and in the smallest window the rows lose how well each tag is known. It is not clear what the page is for.

## What Changes

- The page becomes a short table, one line per tag: name, songs, status and next step, with the tags that need work first.
- Choosing a row opens the tag. Its button goes straight to the next step.
- The panel beside the list goes. The Yes, Partly and No counts, the full test result and the teaching playlist move to the tag's own page, where Rename and Delete already are.
- Ignored genres stay at the bottom, folded until opened.
- A tag's right-click menu in the sidebar offers Rename and Delete tag.

What the sidebar opens does not change: the Personal tags heading opens this page, and a tag opens its songs.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `tags-screen`: the overview is a table without a panel, a tag's details are on its own page, and a tag can be renamed or deleted from the sidebar.

## Impact

- `curria-gui`: `ui/tags_screen.rs`, `ui/tag_songs.rs`, `ui/tag_actions.rs`, `ui/sidebar.rs`, `state/tag_standing.rs`. No change to the library.
- Follows `open-new-tag-from-sidebar`, which touches the same screen.
