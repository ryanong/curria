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

**Half loudness, half onset rate, on a fixed scale.** Each part is `100 * (0.5 * clip((dB + 38) / 33) + 0.5 * clip(onsets_per_second / 10))`, with both halves clipped to 0–1 and dB the mean power level of that part. Loudness alone calls a quiet, busy drum pattern calm; onsets alone call a loud drone calm. Alternative: scaling each song to its own loudest part. It makes every song look equally intense, which is the thing the shape is meant to tell apart.

The constants come from the prototype: with them, the 83 songs use the range without the loud ones flattening at the top.

**Its own table and version.** `intensity_curves(track_id, version, curve)` rather than a field in `AudioFeatures`. Adding a field means raising `features::VERSION`, and training refuses to run while any track's features are at an old version. A separate version means the shape can be retuned without touching the classifier's inputs.

**One pass still does both.** A track needs analysis when its features or its shape are missing or old. The pass measures both, but writes only what was needed, so current feature rows stay byte-for-byte the same.

## Risks / Trade-offs

- [The Rust shapes differ from the prototype the user approved] → Task 2.3 compares both on songs the user has seen, and the two songs that disagreed are checked by ear.
- [Intensity does not match what the user feels] → The formula has its own version, so retuning costs one analysis pass and nothing else.
