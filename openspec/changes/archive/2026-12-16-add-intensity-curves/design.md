## Context

The analysis pass already streams each file once, measures loudness blocks (`dynamics.rs`) and picks onsets (`tempo.rs`). It keeps only whole-track summaries of both.

A prototype outside the repository measured 83 songs from the library with a port of curria's onset detection. Its onset rate differed from the stored one by 0.08 per second on average, with two larger differences: "Ascending, Dawn Sky" (0.93 against 1.97) and "Portal to the Universe" (2.84 against 2.42).

## Goals / Non-Goals

**Goals:**
- One shape per song that looks right to a DJ and is comparable between songs.
- No disruption to training while the library catches up.

**Non-Goals:**
- Using intensity as a classifier input. That would need its own measurement.
- Finding sections, drops or breakdowns.

## Decisions

**Sixty parts for every song.** A fixed count keeps storage and drawing simple, and at 60 each bar is 5 seconds of a 5-minute song. Alternative: a fixed number of seconds per part. It makes long songs costly to draw in a small row for no visible gain.

**Half loudness, half onset rate, on a fixed scale.** Each part is `100 * (0.5 * clip((dB + 41) / 33) + 0.5 * clip(onsets_per_second / 10))`, with both halves clipped to 0–1 and dB the mean power level of that part. Loudness alone calls a quiet, busy drum pattern calm; onsets alone call a loud drone calm. Alternative: scaling each song to its own loudest part. It makes every song look equally intense, which is the thing the shape is meant to tell apart.

The constants come from the prototype, with 38 changed to 41 because the prototype's levels read 3 dB high (see Measurements): with them, the 83 songs use the range without the loud ones flattening at the top.

**Its own table and version.** `intensity_curves(track_id, version, curve)` rather than a field in `AudioFeatures`. Adding a field means raising `features::VERSION`, and training refuses to run while any track's features are at an old version. A separate version means the shape can be retuned without touching the classifier's inputs.

**One pass still does both.** A track needs analysis when its features or its shape are missing or old. The pass measures both, but writes only what was needed, so current feature rows stay byte-for-byte the same.

## Risks / Trade-offs

- [The Rust shapes differ from the prototype the user approved] → Task 2.3 compares both on songs the user has seen, and the two songs that disagreed are checked by ear.
- [Intensity does not match what the user feels] → The formula has its own version, so retuning costs one analysis pass and nothing else.

## Measurements

Taken on a copy of the library: 1,011 tracks, 113.3 hours of audio.

**Against the prototype, on 82 of its 83 songs.** "Uppers Chapter 2 - Samarin Bolga (Kill Emil Edit)" was not found by title.

| | With 38 | With 41 |
|---|---|---|
| Mean difference in overall intensity | -4.49 | -0.08 |
| Mean difference per part | 4.53 | 1.42 |
| Median correlation of the 60 parts | 0.988 | 0.99 |
| Rank correlation of overall intensity | 0.998 | 0.998 |

- **Level.** The prototype mixed to mono with `ffmpeg -ac 1`, which reads 3 dB higher than the plain channel average curria uses. Starting the scale at -41 dB gives the shapes that were approved.
- **Smoothing.** The prototype counted onsets over a window twice as wide as a part. Curria counts them within the part, so its shapes are slightly more jagged.
- **"Ascending, Dawn Sky"** reads 36.0 against 41.2, the largest difference. Curria decodes the silence AAC puts before the music, so the first frame looks like a very large onset, and the onset threshold is relative to the largest. Adding that silence to the prototype's input drops its rate from 2.44 to 0.84 per second; curria has 0.93. This comes from the existing tempo stage. Fixing it would change `AudioFeatures` and need a `features::VERSION` bump.
- **"Portal to the Universe"** reads 44.3 against 42.2. The prototype's 3 dB explains most of it: with a plain average it counts 2.78 onsets per second against curria's 2.84, not 2.42.

Neither song has been checked by ear yet.

**Time.** 2 min 12 s and 2 min 28 s in two runs with 10 workers. No track failed and no stored feature row changed.
