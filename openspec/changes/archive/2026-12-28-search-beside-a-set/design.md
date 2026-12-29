# Design

## Context

- `LibraryState::compared_song` is the selected song of the open set. The ranking, the narrowing, the key marks and the fit on name matches all start from it. So does the suggestions panel's own text.
- `SetPanel::selected` also decides where an added song goes.
- `SetPanel::between` holds the mode, and opening a set puts it back to After this song.
- The config file already keeps the sound output between runs.

## Goals / Non-Goals

**Goals:**
- One place that decides whether the selected song affects the list.

**Non-Goals:**
- Changing how After and Between are measured, or what After this song and Between this and next list.
- Filters beside a set.
- Listing sets among name matches beside a set.

## Decisions

### A third mode, not a way to deselect
Deselecting would also turn the influence off, but an added song would then go to the end of the set, and selecting the next song would turn the influence back on.

### One mode value
An enum of Before, After, Between and Whole library replaces the `between` flag, so no two can be on at once. Opening a set puts Before and Between back to After, and leaves Whole library.

### `compared_song` is empty in Whole library
Everything that affects the list already copes with no compared song, so nothing else needs to check the mode, and no ranking is asked for. The panel needs the selected song and the one after it whatever the mode, to know whether Between this and next is available, so it reads them separately.

- Alternative: check the mode in the ranking, the narrowing, the key marks and the name matches. One could be missed.

### Before ranks by the join, not by likeness
After compares whole songs, which is the same either way round, so Before would list the same songs. Before instead measures how well a song's ending meets the selected song's opening, as Between does for each side. An added song goes before the selected one, and becomes the selected one, so a set can be built backwards.

### One line with two menus
Buttons for every choice left one suggestion in sight at 960×600. A menu for what to list, the song's name and a menu for intensity take one line. A choice takes two clicks instead of one, and Between this and next shows as unavailable in its menu. The song's key and tempo are left to its row in the set. Segments with arrows for intensity, and a summary that unfolds, were drafted too.

### Only Whole library is saved
The config file keeps whether Whole library is on, under `[sets]`. It is off when absent. The other modes depend on the song, so they are not saved.

## Risks / Trade-offs

- [The user forgets it is on and misses the suggestions] → the line always says what is chosen.
- [A long title leaves little room beside the menus at 960×600] → it is cut short; the song is highlighted in the set.
