# Design

## Context

- The Library's list is every song passed through a filter (Every song, Untagged, Not in a set), then a search.
- `SetEntry` holds each set's songs, and `SongKey` is equal for copies of one song.
- Of 1,016 songs, 1,005 have an artist and 969 an album, over 754 artists and 819 albums. Most views will hold one or two songs.

## Goals / Non-Goals

**Goals:**
- Narrowing that works with the filters, search, sorting and next song without each knowing about it.

**Non-Goals:**
- Lists of every artist or album, or artists in the sidebar.
- Splitting "A & B" or "A feat. B" into separate artists.
- Facts or pictures from the internet.

## Decisions

### Narrow the Library, not a new screen
The track list holds an optional `Narrowing`, an artist or an album, applied before the filter. Everything after it works on fewer songs. A separate screen would be mostly empty at one or two songs each.

### Start from all of their songs
Going to an artist clears the search and sets the filter to Every song, so the list and its count agree. The user can then search and filter within it.

### Search every song by feel, then narrow
A search by feel returns the 50 closest songs, which would leave out most of an artist's. While narrowed, the window asks for every song ranked and keeps the artist's. Clearing the chip searches again, as those results are not the closest 50.

### Paused beside a set
Like the filters, the narrowing hides nothing beside a set, where there is no chip to clear it. It applies again back in the Library.

### Who counts as the same
Artists are equal when their whole names match, ignoring case and outer spaces. An album is its title with its album artist, or with the song's artist when there is none, so two albums called "Remixes" stay apart.

### The line is worked out from what is loaded
`ArtistSummary` takes the narrowed songs and the set entries, and gives the counts, the sets with the most of these songs first, and the two commonest tags. Copies count once, by `SongKey`. It is a pure function, worked out again when songs or sets change.

## Risks / Trade-offs

- [A compilation with no album artist shows only one artist's songs] → accepted; grouping by title alone would mix unrelated albums.
- [The set entries could lag behind an edit just made] → the entries are kept in step with each saved set, with a test.
- [The line is long at 960 points] → sets are listed only as they fit, then "+N more".
