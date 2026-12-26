# Proposal

## Why

The sidebar lists every set and tag in one flat run. As sets grow in number, there is no way to group them, and no quick way to reach one by name.

## What Changes

- Sets can be kept in folders, and folders in folders, to any depth.
- A folder's arrow opens it in place. Its name opens it on its own: the sidebar then shows only what is in it, under its name and a back arrow.
- Folders are made, renamed, moved and deleted from the sidebar. Deleting one keeps the sets in it.
- Sets and folders move by dragging or from a menu.
- A small box at the top of the sidebar finds sets, folders, personal tags and saved sound tags by name. ⌘K goes to it.

## Capabilities

### New Capabilities
- `set-folders`: keeping sets in nested folders, and browsing them in the sidebar.
- `sidebar-search`: finding a set, folder or tag by name from the sidebar.

### Modified Capabilities
- `desktop-app`: the sidebar holds folders and the find box, and an open folder takes the sidebar's place.
- `app-shortcuts`: ⌘K goes to the find box.

## Impact

- Library: `src/sets/` gains folders, a migration adds a folders table and each set's folder, and `schema.sql` is regenerated.
- `curria-gui`: `ui/sidebar.rs`, `ui/shortcuts.rs`, `state/navigation.rs`, `state/set_panel.rs`, `workers/query_worker.rs`.
- Build before `add-songs-anywhere`, which drops songs on the sidebar's rows.
