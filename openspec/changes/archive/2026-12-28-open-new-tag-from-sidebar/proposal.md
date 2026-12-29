# Proposal

## Why

The + beside Personal tags in the sidebar opens the tags page but not the screen that creates a tag. With the tags page already open, it seems to do nothing.

## What Changes

- The + opens the same screen as Create a tag, from any screen.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `tags-screen`: creating a tag starts the same way from the sidebar, the tags page and the menu bar.

## Impact

- `curria-gui`: `ui/tags_screen.rs`, `ui/sidebar.rs`. No change to the library.
