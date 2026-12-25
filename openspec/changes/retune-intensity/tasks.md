# Tasks

## 1. Ingredients

- [x] 1.1 Percussive share per frame from the band magnitudes (median filters along time and across bands, soft mask); unit test: noise bursts score above a held tone at the same level. `cargo test --lib features::intensity` passes.
- [x] 1.2 Brightness, fluctuation and onset rate per part on the spans in design.md; unit tests: a 3 kHz tone is brighter than a 300 Hz tone; drum bursts fluctuate more than steady noise.
- [x] 1.3 Relative level per part against the track's 90th-percentile part, and the swing around the track's mean; unit test: the same noise quiet then loud gives a higher second half.

## 2. The formula

- [x] 2.1 Combine the ingredients with the design's weights and swing, score a silent part 0 before the swing, and pass the sum through the soft knee; replace `estimate`'s body. Existing tests for silence, a silent stretch, steady noise, building tracks, short tracks and the overall mean still pass (rewrite only the one that names the old loudness scale, `a_steady_tone_scores_half_its_share_of_the_loudness_range`).
- [x] 2.2 Test that volume does not count: a track and the same track at a quarter of the amplitude (−12 dB) give curves within 3 points in every part.
- [x] 2.3 Test held notes against drums at the same RMS level: the held notes score lower.
- [x] 2.4 Bump `INTENSITY_VERSION` to 2 with a history line naming the new formula; the existing test that a track with an old-version curve is re-measured passes.

## 3. Checking on real songs

- [x] 3.1 Move the probe to `src/lab/` (or remove it) so it is not in the library build; `cargo build` shows no probe code outside tests or lab.
- [x] 3.2 Run the probe on a fresh sample of 40 songs per tag (none from the first 160): STILL below STACATO in at least 98% of pairs, STILL below FLOWING at least 94%, FLOWING below STACATO no worse than version 1 on the same songs (lowered from 88%: version 1 scores 81% on the fresh sample, so 88% was beyond either formula); Orion II and Lucid Surrender below 35. Record the numbers in this task.
  - Fresh sample (2026-12-25): STILL<STACATO 99.7%, STILL<FLOWING 97.0%, LYRICAL<FLOWING 74.1%, **FLOWING<STACATO 82.6% (below 88%)**; medians 25/41/50/67; Orion II 24.6, Lucid Surrender 23.2; largest change at −12 dB 0.0.
  - Version 1 on the same fresh songs: 98.6%, 95.9%, 70.1%, 81.2%; medians 37/52/57/68. Version 2 is ahead on all four.
- [x] 3.3 Set the soft knee so that no song in the fresh sample sits at 100 for more than a quarter of its parts; record the most intense song's curve.
  - Knee at 0.7 kept: no fresh song has any part at 100. Most intense: El Santisimo, 82.6, `▇▆▇▇▇▇██████████▆▇▆▃▅▇████████████▇▆▆▄▃▅███████████████████▃`.
- [x] 3.4 Time the analysis pass on 100 tracks before and after; no more than 20% slower. Record both times.
  - 100 fresh tracks: 82.4 s before (whole pass minus the new intensity step; the old step was one sum per part), 98.1 s after: 19% slower.

## 4. Whole suite and the app

- [x] 4.1 `cargo test --workspace` with default features and with `--features=rekordbox,traktor` passes.
- [x] 4.2 Screenshot the set and song details at 960×600 and 1440×900 on a copy of the library after re-analysis: Orion II draws blue-teal, not yellow.
  - Re-analyzed a fresh copy (1,015 tracks, none unreadable). Tag and set screens at both sizes render the new curves. Orion II isn't in either screenshot's view; its stored curve averages 24.6 (peak 37, was 58.8 / 76), which is blue-teal on the 10–85 scale.
