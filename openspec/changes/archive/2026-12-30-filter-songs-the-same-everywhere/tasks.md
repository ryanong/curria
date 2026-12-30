# Tasks

## 1. What the filters need to know

- [x] 1.1 Give `ListedTrack` its sound tags, read in one query with switches by hand applied. Verify with library tests for a member, a song switched on and one switched off
- [x] 1.2 List songs again when a sound tag is saved, removed or switched. Verify with state tests

## 2. The filters

- [x] 2.1 Add `SongFilters` with key, BPM, intensity, length, tags and not in a set. Verify with unit tests for every scenario in `song-filters` on what a filter lists, edges included
- [x] 2.2 Add All that blend and close BPM, given the songs fitted to. Verify with unit tests for one song, two songs, none, and a song without a key or BPM
- [x] 2.3 Use it in the Library in place of the tag and song filters, cleared by going to an artist or album. Verify with state tests, and that renaming or deleting a chosen tag is followed
- [x] 2.4 Use its own copy beside a set in place of the intensity level, in every mode, cleared by opening another set. Verify with state tests that neither place narrows the other
- [x] 2.5 Rank every song when a filter is on. Verify with a state test of a passing song far down the ranking, and time a filtered search on a copy of the real library

## 3. The filter row

- [x] 3.1 Draw the row with its values, Clear and More, for the widths of the Library and the set. Verify with window tests that every filter is reachable at 960×600 and by keyboard
- [x] 3.2 Add the key menu, written as chosen in Settings, with blending keys marked beside a set. Verify with window tests under Camelot, Musical and Both
- [x] 3.3 Add the BPM menu: range, half and double time, no steady tempo, and close to the selected song. Verify with window tests, including an empty end and ends the wrong way round
- [x] 3.4 Add the Intensity, Length, Tags and Not in a set controls. Verify with window tests for several tags, with all and with any
- [x] 3.5 Remove the Filters button and the intensity menu, and say when no song passes. Verify with window tests, and that no unused code is left

## 4. Sorting beside a set

- [x] 4.1 Sort the songs beside a set by their headings, with Fit returning to best fit. Verify with state tests for both directions, ties and another set, and a window test of the headings

## 5. The whole

- [x] 5.1 Let the screenshot example open each menu and set filters, and list its new words in `CLAUDE.md`. Check the Library and a set at 960×600 and the default size, with five suggestions in sight at 960×600
- [x] 5.2 Run the workspace's tests with the default features and with `--features=rekordbox,traktor`; both pass
