# Tasks

## 1. One way to show progress

- [x] 1.1 Remove `Progress` and dim a shape only after the position of a loaded song. Verify with unit tests that a song with no position is not dimmed anywhere, and one a quarter played is dimmed only after a quarter
- [x] 1.2 Have `IntensityShape` ask the player where its song is, in place of a `played` value from each caller. Verify with tests that the loaded song has a position, playing and paused, that any other song has none, and that the position moves to the next song when it starts
- [x] 1.3 Use it in all eight places: Library rows, songs beside a set, songs of a new tag, the set's picture, the set's rows, New songs, song details and the player bar. The set's picture shows the line without dimming. Verify that no caller passes a position and no unused code is left
- [x] 1.4 Beside the line in the set's picture, show the time played and the time left in the set, and only the pointer's times while the user points at the picture. Verify with tests of the times for a song in the set and one outside it, and with screenshots with and without the pointer on the picture

## 2. Whole app

- [x] 2.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`. Verify that both pass
- [x] 2.2 On a copy of the library, take screenshots with a song playing in the Library with its details, in New songs, and in a set, at 960×600 and the default size. Verify that the line and the dimming match in each, that the set's picture has the line and no dimming, that other songs are in full colour, and show the set's small rows and picture to the user
