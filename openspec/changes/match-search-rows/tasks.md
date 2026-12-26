# Tasks

Build after `add-media-keys`, which adds the list a song is played from. Screenshots use a copy of the library.

## 1. Columns that fit

- [x] 1.1 Choose columns by width in one function. Verify with unit tests at 364, 635 and 688 points, and for a personal tag's answers
- [x] 1.2 Use it in `SongList`, keeping the sorting when its column is left out. Verify with screenshots of Library and a personal tag at 960×600, 1280×860 and a width where every column fits

## 2. Two-line sound results

- [x] 2.1 Give the likeness apart from the full reason. Verify with unit tests, including a hit with no score
- [x] 2.2 Show the likeness on the artist's line. Verify with a `search=love` screenshot that no text is cut off
- [x] 2.3 Show the full reason in the song details panel below the genre field. Verify with state tests for a sound result, a name match and a cleared search

## 3. Name matches as library rows

- [x] 3.1 Move the song row's cells to a shared module with no change to the library. Verify with before and after screenshots
- [x] 3.2 Draw song name matches with them, with the type in place of tags, playable. Verify with a screenshot, and a state test that next skips a set
- [x] 3.3 Draw set name matches in the same columns, with "Set" on the second line when the type is left out. Verify with a screenshot of a search that matches a set, at 1280×860 and 960×600
- [x] 3.4 List as many names as leave a sound result in sight. Verify with unit tests of the count and a 960×600 screenshot

## 4. Name matches beside a set

- [x] 4.1 Draw them with the suggestions' row, keeping the fit words on the second line. Verify with a screenshot of `set` with a search, and a state test that adding one puts it after the selected song

## 5. No Suggestion column

- [x] 5.1 Leave suggested tags out of song lists, heading and sorting included. Verify with a unit test and a screenshot of Library

## 6. No add button without an open set

- [x] 6.1 Leave the set button out of the Library's songs, name matches and sound results. Verify with unit tests and screenshots of Library and of a search
- [x] 6.2 Leave it out of the tag screens too. Verify with screenshots of a personal tag, its Suggestions and a sound tag

## 7. Suggestions only beside a set

- [x] 7.1 Compare songs with the set's selected song only while the set is open. Verify with state tests for Library and for returning to the set, and a screenshot of Library with a set song selected

## 8. Integration

- [x] 8.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
