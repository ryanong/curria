# Tasks

## 1. Level and movement

- [x] 1.1 Add the level: onsets, density, percussive and optional tempo to a value from 0 to 100, on the spans and weights in design.md. Unit tests: slower scores lower, sparser scores lower, and no tempo scores above 60 BPM; `cargo test --lib features::intensity` passes.
- [x] 1.2 Move a curve to a level as in design.md. Unit tests: peaks and dips keep their order both ways, a part lowered past its own height stays above 0, a silent part stays 0; the same command passes.
- [x] 1.3 Add `MeasuredIntensity` with `at_tempo`, joining 1.1 and 1.2. Unit test: the same measurement at 75 and 125 BPM gives a lower and a higher overall intensity.

## 2. Measuring and storing

- [x] 2.1 Have the analysis pass return a `MeasuredIntensity`. The existing tests for silence, builds, held notes against drums, and volume (within 3 points at -12 dB, now also after `at_tempo`) pass.
- [x] 2.2 Add the migration for the three columns and regenerate `schema.sql` with `UPDATE_SCHEMA=1 cargo test --lib schema_file`; the migration tests pass.
- [x] 2.3 Store and read `MeasuredIntensity` in `IntensityRepository`, and bump `INTENSITY_VERSION` to 4 with a history line. `cargo test --test intensity --test reanalysis_requests --test hidden_songs` passes.

## 3. Reading

- [x] 3.1 Give `ListTracks` the corrected curve from the song's shown tempo. Integration test: changing a song's BPM from 140 to 70 lowers its listed intensity, and analysis has nothing planned.
- [x] 3.2 Give `SongTraits` the same corrected curve. Integration test: a song's intensity for next-song fit equals its listed one.

## 4. Whole checks

- [x] 4.1 `cargo test --workspace` passes with the default features and with `--features=rekordbox,traktor`.
- [x] 4.2 Analyze a copy of the library again and compare the reference values in design.md: each within 1 point at the same shown tempo. Record any that differ here. Result: 1000 songs measured, all 11 reference songs within 1 point.
- [x] 4.3 Screenshot a set and the song details from that copy at 960×600 and 1440×900: Ole draws green and yellow with no red, and Down the Road keeps its shape.
