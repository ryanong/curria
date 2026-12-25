# Proposal

## Why

Calm songs mastered loud read as moderate or intense. Intensity is half absolute loudness and half onset rate. Modern masters put quiet ambient pieces as loud as dance music, and the onset detector counts slow pad swells as onsets because its threshold is relative to each song's own biggest jump. Orion II (Peter Sandberg) and Lucid Surrender (Entheo), both tagged STILL, score 59: yellow in the picture, as intense as a typical FLOWING song.

A probe on 160 tagged songs (40 each of STILL, LYRICAL, FLOWING and STACATO) found measures that ignore mastering and separate the tags better.

## What Changes

- Each part's intensity is built from what the part sounds like, not how loud the file is:
  - percussive share: how much of the part's energy is hits rather than sustained sound (35%)
  - brightness: the spectral centroid on a log scale (25%)
  - fluctuation: how much the level moves within each second (20%)
  - onset rate (20%)
- Loudness counts only within the song: a part louder than the song's average rises, a quieter one falls. Turning a whole song up or down no longer changes its curve.
- The scale leaves headroom, so the most intense songs do not all sit at 100.
- The intensity version goes to 2, so the next analysis pass measures every song again. Other audio features are untouched.

Measured on the 160 songs:

| | Now | After |
|---|---|---|
| STILL below FLOWING | 96% of pairs | 97% |
| FLOWING below STACATO | 89% | 92% |
| LYRICAL below FLOWING | 74% | 65% |
| Orion II / Lucid Surrender | 59 / 59 | 25 / 23 |

LYRICAL and FLOWING overlap more, because absolute loudness was what told them apart. They differ more in feel than in intensity; personal tags, which see the sound embeddings, are the place to separate them.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `audio-analysis`: the "Intensity over the length of a track" requirement changes what a part's intensity combines, and adds that a track's volume does not change it.

## Impact

- `src/features/intensity.rs`: the formula, `INTENSITY_VERSION` 1 → 2, its tests.
- The analysis pass re-measures intensity for every track once; with a large library this takes a while, as when intensity was first added.
- Everything that reads intensity shifts: the set picture and rows, the song details shape, "More intense" / "Calmer", next-song fit, and the moment words on the set picture. No code changes there.
- The exploration probe (`src/features/intensity_probe.rs`) is not part of the change; it is removed or moved to `src/lab/`.
