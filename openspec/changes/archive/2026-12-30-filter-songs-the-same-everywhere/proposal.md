# Proposal

## Why

The Library hides its few filters behind a button, and beside a set only intensity can be chosen. Key and BPM, which decide what mixes, cannot be filtered by at all, and suggestions cannot be sorted.

## What Changes

- One row of filters under the search box, in the Library and beside a set: Key, BPM, Intensity, Length, Tags and Not in a set. It replaces the Filters button and the intensity menu beside a set.
- The key menu lists the 24 keys as chosen in Settings: Camelot, musical or both.
- Beside a set, Key also offers all that blend with the selected song, and BPM all that are close to it.
- The Tags menu holds personal and saved sound tags. Several can be chosen: songs with all of them, or with any.
- The songs beside a set can be sorted by their column headings. Best fit stays the usual order.
- The Library and the set keep their filters apart.
- Untagged becomes "No personal tag" in the Tags menu, and a suggested tag no longer counts as having it, neither there nor when filtering by a tag.

## Capabilities

### New Capabilities
- `song-filters`: what songs can be filtered by, what each filter lists, and how filters look and combine wherever songs are searched.

### Modified Capabilities
- `library-screen`: the Filters button goes.
- `sets`: suggestions are narrowed by every filter, not only intensity, and can be sorted.
- `artist-and-album-views`: going to an artist or album clears every filter.

## Impact

- Library: listed songs also carry their sound tags. No change to stored data.
- `curria-gui`: the toolbar, the compare bar, the list beside a set, the state behind them, their tests and the screenshot example.
- Design: canvas "One search for the library and sets", version A1.
