# Proposal

## Why

Duplicating a set means opening it first, because only the open set's ⋯ menu offers it.

## What Changes

- A set's right-click menu in the sidebar offers Duplicate, below Move to folder.
- It works on any set, open or not. As from the ⋯ menu, the copy goes in the original's folder and opens.

## Capabilities

### Modified Capabilities
- `journeys`: a set can be duplicated from the sidebar.

## Impact

- `curria-gui`: `ui/sidebar/shelf.rs`, `ui/set_header.rs`, `state/set_panel.rs`, `workers/query_worker.rs`.
- Builds on `organise-sidebar`, which adds the right-click menu.
