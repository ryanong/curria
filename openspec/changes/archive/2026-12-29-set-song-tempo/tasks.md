# Tasks

Start once `correct-intensity-level` is done.

## 1. Storing and showing

- [x] 1.1 Add the `chosen_tempos` migration, regenerate `schema.sql` with `UPDATE_SCHEMA=1 cargo test --lib schema_file`, and add the table to the answers carried over to a matched song. The migration tests pass, and a test shows the tempo follows a matched song.
- [x] 1.2 Add `ChooseTempo` to set and take back a tempo for a song and its copies, refusing numbers outside 30 to 300. Integration tests cover copies, a later sync with another file BPM, and taking it back.
- [x] 1.3 Make the chosen tempo `ShownTempo`'s first choice. Integration test: changing a song from 140 to 70 lowers its listed intensity, and analysis has nothing planned.

## 2. Everything else that uses tempo

- [x] 2.1 Use the chosen tempo in `LoadSongTraits`. Integration test: a song's fit beside another changes with its tempo.
- [x] 2.2 Use the chosen tempo in the BPM search filters. Test: a song measured at 142 and set to 71 is found between 65 and 75, and not between 135 and 150.
- [x] 2.3 Let chosen tempos vote for half or double time, and leave them out of the agreement check. Tests in `tests/song_tempo.rs` cover both.
- [x] 2.4 Offer the chosen tempo to the home, and update or remove a waiting BPM change when it is set or taken back. Integration tests cover each.
- [x] 2.5 Test that a chosen tempo leaves the classifier's inputs unchanged, in `tests/classifier_inputs.rs`.

## 3. The panel

- [x] 3.1 Add `TapTempo`. Unit tests: eight taps half a second apart give 120, three taps give nothing, and a 4-second pause starts again.
- [x] 3.2 Add the worker command, and reread the open list, details and suggestions after it. State tests show the new BPM and intensity in the list and the details.
- [x] 3.3 Make Tempo in the song details editable: field, Tap, "Use original", Return, Esc and the reason a number is refused. GUI tests cover typing, tapping with T, Esc, and selecting another song.
- [x] 3.4 Screenshot the panel while setting a tempo at 960×600 and 1440×900, in Library and New songs: nothing is cut off.

## 4. Whole checks

- [x] 4.1 `cargo test --workspace` passes with the default features and with `--features=rekordbox,traktor`.
- [x] 4.2 On a copy of the library, set Bosque Catedral to 160 and take it back: its graph rises and returns, and no change is written to Music.
