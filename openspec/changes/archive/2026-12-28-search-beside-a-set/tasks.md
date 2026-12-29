# Tasks

Screenshots use a copy of the library.

## 1. The mode

- [x] 1.1 Replace the `between` flag with one mode value that includes Whole library, and leave `compared_song` empty in it. Verify with state tests: the library and a search by feel are complete and in their own order, no ranking is asked for, name matches carry no fit or direction, and an added song goes after the selected one
- [x] 1.2 Keep Whole library when another song is selected or another set opens, while Between this and next goes back to After this song. Verify with state tests

## 2. Remembering it

- [x] 2.1 Keep Whole library in the config file, off when absent. Verify with a config test, and state tests that it is on after a restart and that the file's other values are kept

## 3. The panel

- [x] 3.1 Show the choices with or without a selected song, and hide the song lines, Similar, More intense, Calmer, the Fit column and the key marks in Whole library. Add a word for it to the screenshot example and to `CLAUDE.md`. Verify with screenshots at 960×600 and the default size, with and without a search
- [x] 3.2 Put the search at the top of the panel, above the choices. Verify with screenshots at 960×600 and the default size, with and without a search
- [x] 3.3 Add Before this song: rank songs by how their ending meets the selected song's opening, put an added song before the selected one, and go back to After this song in another set. Add a word for it to the screenshot example and to `CLAUDE.md`. Verify with ranking and state tests, and screenshots at 960×600 and the default size
- [x] 3.4 Replace the heading and the buttons with one line of two menus, and show All, Name and Feel beside a set only while searching. Verify with window tests that choosing from each menu works and that the switch comes with a search, and screenshots at 960×600 and the default size

## 4. Integration

- [x] 4.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
