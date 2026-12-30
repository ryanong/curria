# Tasks

Screenshots use a copy of the library.

## 1. Measuring

- [x] 1.1 Lower the beat cutoff to 0.10 and raise the features version. Verify with tempo tests: a beat between 0.10 and 0.30 keeps its candidates, and a drone has none
- [x] 1.2 Suggest a tempo from the intensity without tempo, and choose the nearest of the strongest candidate, its half and its double. Verify with tests for a calm song, an intense one, and a half or double outside the tempos considered
- [x] 1.3 Let intensity choose for weak beats and where the two ways disagree, grade both as estimates and below 0.10 as none, and raise the tempo version. Verify with grade tests at 0.05, 0.10, 0.29, 0.30 and 0.40, and one that measuring twice gives the same tempo
- [x] 1.4 Analyze a copy of the library and compare measured tempos with known ones using `examples/tempo_validation.rs`. Verify that at least 85% of songs between 0.10 and 0.30 are within 2 BPM or 3%, that sure tempos still pass the 95% check, and that Sacred Space measures about 66

## 2. What is shown

- [x] 2.1 Work out one shown value for each song: a number, an estimated number, Ambient or nothing. Verify with tests for each source, a song not analyzed, and one too short
- [x] 2.2 Use the shown tempo for how songs fit in a set. Verify with tests for an estimate at half its strongest candidate, and an Ambient song counting as unknown
- [x] 2.3 Show `~66` in every song list, song details and the player bar, and an Ambient song as `∞` in lists and the player bar and `Ambient` in song details, and sort Ambient before the lowest number. Verify with state and sorting tests, and screenshots of the Library, a tag, New songs, a set and song details at 960×600 and the default size
- [x] 2.4 Setting a tempo on an estimated or Ambient song shows it unmarked, and Use original brings back what was shown. Verify with state tests

## 3. Writing to Music

- [x] 3.1 Add `is_estimate` to `written_bpms` with a migration and the regenerated `schema.sql`, record it on approval, and show a written estimate as an estimate while the file still has it. Verify with migration, schema and repository tests, including a BPM changed in Music since
- [x] 3.2 Queue sure and estimated BPMs separately, and corrections of BPMs curria wrote. Verify with tests that estimates are never in the sure offer, a file's own BPM is never replaced, no song is queued twice, and changes already waiting can still be read
- [x] 3.3 Write a correction only while Music still has the BPM curria wrote. Verify with tests, and an `#[ignore]` test against Music that the user agrees to run
- [x] 3.4 Offer the two in Settings with their counts, and mark estimates in Sources. Verify with state tests, and screenshots of both at 960×600 and the default size

## 4. Integration

- [x] 4.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`; both pass
