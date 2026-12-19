## Context

The GUI is gpui (`curria-gui`). Areas are switched in `state/navigation.rs` and drawn by `ui/main_window.rs` with a top `nav_bar.rs`. Library, New songs, tags and journeys each draw their own side panel (`teach_aside.rs`, the journey panel, the new songs screen). `add-sound-tags` planned a fixed top bar; this change replaces it.

## Goals / Non-Goals

**Goals:** one frame and one song details view reused by every list; a sidebar that doubles as the list of sets and tags.

**Non-Goals:** new behaviour for tags, sets or sources (other changes own those); themes or resizing panels by dragging.

## Decisions

- **Frame as one view, areas as content.** `main_window` owns sidebar, main, right panel and player; each area supplies only its main and right content. Alternative: keep per-area layouts and align styling — rejected, it drifts again.
- **Song details is one view with a bottom slot.** The area passes the bottom part (tag answers, confirm tiles). Alternative: one panel per area sharing helpers — the user wants them exactly alike, so share the view itself.
- **Sidebar destinations are data.** Navigation becomes `Library | NewSongs | Set(id) | PersonalTag(id) | SoundTag(term) | Sources`, so sets and tags open like areas and keep their state when the user returns.
- **Collapsed width is a stored preference**, not per-area state.
- **Right panel is fluid** (flex grow 1 against main's 2) with a minimum width; on narrow windows it wraps below.

## Risks / Trade-offs

- [Lists of sets and tags grow long] → the sidebar scrolls between New songs and Sources.
- [Superseding `add-sound-tags` 5.2] → that task is changed to point here; land this change first or alongside.
