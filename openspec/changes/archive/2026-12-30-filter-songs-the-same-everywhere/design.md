# Design

## Context

- The Library's filters live in `TrackList` (one tag, one `SongFilter`) and pause beside a set. The set's intensity level lives in `SetPanel` and is applied in `Comparison`.
- `ListedTrack` has the key, BPM, intensity, length and personal tags. Sound tag membership is stored apart and read one term at a time.
- A search returns only the closest songs, except in a narrowed Library, where it ranks every song (`SearchReach::EverySong`).
- `Sorting` and `TrackColumn` already sort the Library table and a set's sections.

## Goals / Non-Goals

**Goals:** one description of a filter, used by both places, and one row of controls that draws it.

**Non-Goals:** saved filters, ranges of intensity, choosing several keys by hand, or filtering by genre, year, rating or play count.

## Decisions

**One `SongFilters` value, held twice.** It holds the choice for each filter and answers whether a song passes. The Library and the set each own one, so neither needs pausing and `pause_filters` goes for filters. The artist or album narrowing is the Library's alone and is not looked at beside a set. Alternative: one shared value, rejected because a Library filter would silently hide suggestions.

**What a filter compares with is passed in.** All that blend and close BPM depend on the songs being fitted to, and Not in a set on the sets. `SongFilters` stores the choice ("blends"), and the caller gives the context, so following another selected song needs no update of the filter.

**Filters read what the row shows.** Key goes through `RowKey` and BPM through `ShownBpm`, rounded as shown, so a listed song never seems to contradict its filter. All that blend uses `KeyFit`, the same rule as the yellow marks. The library's own search filters, which use computed values only, are not used.

**The window filters, not the query worker.** With any filter on, a search asks for every song and the window narrows the ranking. This is how a narrowed Library already works. The tag is no longer sent with the search.

**Sound tags come with each listed song.** `ListTracks` reads all memberships in one query, with switches by hand applied, and `ListedTrack` gains the names. Songs are listed again when a sound tag is saved, removed or switched.

**Close means within 6%,** a usual pitch range on DJ decks. The ends are rounded to whole numbers and shown.

**Sorting beside a set is kept in `SetPanel` and applied to the shown songs,** so playing on, the keyboard and the rows all follow one order. The sort is stable, which keeps best fit among equals.

**Name matches beside a set are still not narrowed,** as now: someone searching a name wants that song. In the Library they are narrowed, also as now.

**One control per filter, one row that fits them.** `FilterRow` is given the filters that fit and puts the rest under More. Beside a set its buttons have no arrows, and long values (such as `12A C#m`, `120–140` and `Level 10` together at 960×600) wrap onto a second line instead of being cut off. The key menu is a grid of four columns, as 24 lines would not fit at 960×600. The toolbar and compare bar lose their own filter code.

## Risks / Trade-offs

- [The row takes about 40 px beside a set, where five suggestions must stay in sight at 960×600] → Checked with a screenshot. By the sizes in use, five still fit.
- [Ranking every song on each filtered search is slower] → A narrowed Library already does it. Measure it on the real library before and after.
- [Filtering by a tag, and No personal tag, no longer count suggestions] → This matches what rows show. The tag's own screen still lists its suggestions.
- [`delete-set-from-sidebar` also changes the `sets` spec] → It changes other requirements, so either can be archived first.
