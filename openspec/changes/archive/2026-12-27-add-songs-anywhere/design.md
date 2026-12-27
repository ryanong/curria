# Design

## Context

- Song rows can already be dragged (`DraggedSong`), but only the open set takes a drop.
- Only the open set can be edited. Its edits go through `EditedSet`, which holds its undo steps, and each save replaces the whole stored set.
- Personal tags are answered with `QueryCommand::Label` and sound tags with `SoundChange::Switch`. `undo_rating` puts a personal tag back as it was.
- Messages (`Notice`) are text only.
- The component library has right-click menus with side menus, a row menu on its table, and ⇧F10 to open them.

## Goals / Non-Goals

**Goals:**
- One way to add a song, shared by dropping, the menu and pasting.
- One place that says what each kind of target does with a song.

**Non-Goals:**
- Acting on several songs at once.
- Dragging, or the menu, in New songs, where answers wait for Confirm, and dragging from the player.
- Taking songs out from the menu. That stays in the set and the song details.
- Making a new set or tag from the side menus.

## Decisions

### One target type
`SongTarget` is a set, a personal tag or a sound tag. `LibraryState::add_song(song, target)` does the work and reports the outcome: added, or already there. The sidebar, menu and paste only choose the target.

### The open set is edited in memory, others in the library
For the open set, `add_song` goes through `EditedSet`, as saving it replaces what is stored and would lose a song added underneath. For any other set, a library call adds the song at the end of the last section in one transaction, and does nothing when the set has it.

- Alternative: open the other set, edit it and return. It would lose the open set's undo steps and selection.

### Personal tags get Yes
Adding to a personal tag is answering Yes, also when the answer was Partly or No, because the user has just said the song belongs.

### Undo is held by the message
A message may carry an `UndoAdd`: the song, the target and what was there before. Undo first checks that the song still stands as the add left it, and otherwise says that it has changed since. In a set that means the same section and the same songs around it, not the same index, as other songs may come and go. A sound tag's earlier switch, or its absence, is put back, so a song goes back to following its likeness.

### A song on the clipboard
Copy writes "Artist – Title" as text, with the song's id as the clipboard's metadata. Paste acts only when that id is there, so text copied from elsewhere never adds a song. Text fields handle ⌘C and ⌘V first.

- Alternative: remember the copied song in the app. It would paste an old song after the user copied something else in another app.

### The library's side menu, with a search box in it
The component library's side menu is used; the app does not draw its own. The first task tried it, and `tests/search_menu.rs` holds the result. The search box is the menu's first item, one that cannot be chosen, so typing goes to the box while ↑, ↓, Return and Esc go to the menu. Two things need care:
- Entered from the keyboard, the menu takes the focus and passes it to the box. Opened by pointing, the first menu keeps the focus until the pointer comes in, so its own arrows still work.
- ← in an empty box goes back to the first menu.

### The main window opens the menu on a song
The component library opens a table's row menu only when the table has the focus, and works out the row itself. In curria the selected song is held in the state, the main window has the focus, and songs are also listed outside tables. So one menu host in the main window draws the menu for every kind of row. A row opens it by right-click, and ⇧F10 opens it for the selected song.

### What was used latest
`sets` gains `updated_at`, set by every save and starting as the creation date. `sound_tag_switches` gains `switched_at`. A sound tag's latest use is its latest switch, or when it was saved. A personal tag's is its latest rating by the user in the label history. Ratings from playlists and genres do not count.

## Risks / Trade-offs

- [A drop on the wrong tag teaches it and queues a genre change] → Undo withdraws both, and the row under the pointer is marked before the drop.
- [The message goes before the user presses Undo] → a message with Undo stays longer, and the change can be made by hand in the song details or the set.
- [Rows are small targets] → the whole row takes the drop, and a dragged song scrolls the sidebar near its edges.

## Migration Plan

One migration adds the two dates. Sets start at their creation date. Switches made before it have no date, so those sound tags sort by when they were saved.
