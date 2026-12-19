## Why

Teaching a new tag currently happens in a separate side panel one song at a time, and a tag's own songs have no place to be checked or corrected. In the unified frame, a tag should open like a playlist: its songs in the main list, answered right there, with the song details beside them.

## What Changes

- Personal tags overview (opened from the sidebar heading): each tag's songs, status (just started, still learning, reliable), the reason in plain words, and a next-step button; ignored genres below it.
- Opening a tag lists its songs, least sure first, with a "Feels TAG?" Yes / Partly / No column; the song details panel sits beside it.
- New tag: name, a description that fills the list with the closest songs, answers in the list with keys 1, 2, 3 for the selected song, a counter of Yes answers toward what readiness needs, Finish later and Create tag. The teaching side panel goes away.
- Rename and delete a tag.

## Capabilities

### New Capabilities

### Modified Capabilities
- `tags-screen`: teaching moves into the song list with number keys; a tag's songs can be reviewed in place; tags can be renamed and deleted.

## Impact

- `curria-gui`: `tags_screen.rs`, `new_tag_screen.rs`, `new_tag_songs.rs`, `teach_aside.rs` (removed from new tag), `state/tag_draft.rs`, `state/teach_key.rs`; library: rename/delete tag use cases with genre rewrites (`review-import-tags` writer).
- Depends on `unified-app-shell` for the frame and song details.

## Design reference

"Curria unified" canvas: https://claude.ai/artifact/4gJNrJaLb1HVufBiUSB1vE, boards: Personal tags (`Tags`), Personal tag (`Tag`), New tag (`NewTag`).
