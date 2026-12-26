# Design

## Context

- The library and tag screens draw songs with `SongList`, a table delegate with fixed columns (`Place`) and 60-point rows. Name matches are separate 52-point rows in `NameMatches`.
- `SongList`'s columns need 736 points: 586 fixed and 150 for the song. The list has about 635 in a 1280 window with details open, and 364 in the smallest window.
- `SongList::song` adds the search reason as a third line, which 60 points cannot hold.
- Beside a set, suggestions are `NarrowSongList` rows with their own columns.

## Goals / Non-Goals

**Goals:**
- One drawing of a song row, used by the library and by name matches.
- Column choice as a pure function of width.

**Non-Goals:**
- Sorting name matches, showing tags on them, or playing a whole set from its row.
- Redesigning the narrow rows beside a set.

## Decisions

### Share the cells, not the table
The cells `SongList` draws (play button, song, shape, key, tempo, length) move to a `song_row` module. `SongList` and `NameMatches` both call it, and both take widths from the same column layout, so they line up. `NarrowSongList`'s row is shared with name matches beside a set in the same way.

- Alternative: put name matches in a second table. Two scrolling tables on one screen, and the delegate would have to hold sets as well as songs.
- Alternative: one table with section rows. Sorting would have to leave the names alone, and the table has one row type.

### Columns are chosen by width
`Columns::fitting(width, kind)` returns the places that fit, removing Tempo, Key, Feel and Shape in turn until what is left and 150 points for the song fit. After all four, 290 points are needed, which fits in 364. On a personal tag's screen Feel holds the answers, so it stays and Length goes last instead; the song takes what remains. The sorting is kept when its column is left out.

- Alternative: scroll sideways. The add button would stay hidden, which is the problem being fixed.

### No add button without an open set
A set is selected only while it is open, and then the narrow suggestions replace the Library's table. The button in the Library and on tag screens therefore changed a set out of sight, so their table has no Set place.

### Type in place of tags
In name rows the Feel place holds "Song" or "Set". Where that place is left out, a set's second line starts with it: "Set · 14 songs". Songs need no label there.

### Split the reason
`search_reasons` gives the likeness apart from the full reason. The row shows the likeness beside the artist, and the details panel shows all of it. The likeness does not shrink; the artist does.

### Number of names from the height
`LibraryScreen` works out how many 60-point rows leave room for the SOUNDS LIKE heading, the table's header and one row, between one and five. With Name chosen, or no sound results to show, every name or five are listed as today.

## Risks / Trade-offs

- [Taller name rows push sound results down] → the count follows the height.
- [Tag screens change at narrow widths] → intended: they cut off the same columns today. Screenshots cover both.
- [Intensity is missing in the smallest window] → it stays in the song details panel.
- [Moving cells could change the library's look] → compare screenshots before and after at a width where every column fits.
