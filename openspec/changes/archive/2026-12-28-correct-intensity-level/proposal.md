# Proposal

## Why

Songs with crisp percussion read as far more intense than they feel. Ole (Madrid de los Austrias) scores 80 and draws mostly red, level with club tracks, though by ear it is a 4 or 5 out of 10. Three quarters of the formula rewards drum hits, the rest rewards brightness, and nothing in it knows how fast or how full a song is.

The ups and downs within a song are mostly right: Down the Road (C2C) already looks good. It is the height of the whole graph that is wrong.

## What Changes

- Each song's graph keeps its shape and moves to a corrected level, built from:
  - how busy it is with onsets (35%)
  - how full it sounds, against sparse hits with space between them (25%)
  - how percussive it is (20%)
  - its tempo, as the app shows it (20%)
- A song with no known tempo is scored on the other three, not treated as slow.
- When a song's shown BPM changes, its intensity follows without analyzing the song again.
- Raised graphs keep room at the top and lowered ones are not cut off at the bottom.
- Every song is analyzed for intensity once more.

Results on the 1,000-song library, and by ear on a batch of 38 songs in the app, where the graphs looked right:

| | Now | After |
|---|---|---|
| Ole | 80 | 55 |
| Silver Morning Sun | 65 | 45 |
| Middle Eastern Promises | 41 | 71 |
| Countless Roads | 58 | 29 |
| FLOWING below STACATO | 93.3% of pairs | 95.9% |
| STILL below FLOWING | 94.6% | 93.8% |
| LYRICAL below FLOWING | 72.0% | 72.0% |

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `audio-analysis`: what a song's intensity combines changes, and it now depends on the song's shown tempo.

## Impact

- `src/features/`: the analysis pass also keeps each song's level ingredients; `INTENSITY_VERSION` goes to 4.
- One migration adds columns to `intensity_curves`.
- The song list and the set suggestions read the corrected graph. The drawing code does not change.
- Everything that uses intensity shifts: graphs, sorting by intensity, Similar, More intense and Calmer, and next-song fit.
- Intensity remains no input to the classifier.
