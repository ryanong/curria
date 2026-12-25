# Design

## Context

`src/features/intensity.rs` turns a track's `FrameSeries` and the tempo stage's onsets into 60 parts. Each part today is `50% loudness (absolute dBFS, −41 to −8) + 50% onset rate (0 to 10 per second)`. The series already holds everything the new formula needs per frame: energy, the onset envelope, 64 log-spaced band magnitudes and the spectral centroid. No new decoding or model is needed.

The weights and spans below come from a probe run on 160 tagged songs; see proposal.md for the results.

## Goals / Non-Goals

**Goals:**
- A part's score depends on what it sounds like and how loud it is compared with the rest of its track, never on the file's overall level.
- Same cost as today: one pass over the frames already in memory.

**Non-Goals:**
- Separating LYRICAL from FLOWING. That is left to personal tags.
- Learning intensity from tags or from the sound embeddings. Intensity stays a fixed formula, the same for every library.
- Changing how intensity is shown or used; only its values change.

## Decisions

**Per part, four ingredients, each from 0 to 1:**

| Ingredient | How | Span | Weight |
|---|---|---|---|
| Percussive share | Median-filter the band magnitudes along time (±8 frames: sustained sound) and across bands (±4 bands: hits); each band's energy is split by the soft mask hit² / (hit² + sustained²); share of the part's band energy that is hits | 0.05 → 0, 0.45 → 1 | 0.35 |
| Brightness | Energy-weighted spectral centroid, on a log scale | 400 Hz → 0, 3 kHz → 1 | 0.25 |
| Fluctuation | Standard deviation of frame level in dB within each second, averaged over the part | 0.5 dB → 0, 6 dB → 1 | 0.20 |
| Onset rate | Onsets per second from the tempo stage | 0 → 0, 8 → 1 | 0.20 |

Then a swing: `+ 0.35 × (relative level − the track's mean relative level)`, where a part's relative level is its level against the track's 90th-percentile part, mapped from 24 dB below → 0 to level → 1. This lifts the louder passages of a track and lowers its quiet ones while leaving the track's overall score to its sound.

Alternatives tried on the probe:
- *Scaling each part by its relative level* (multiplying instead of adding): flattened builds such as New Dawn's to one or two steps.
- *Keeping some absolute loudness*: the only input that helped LYRICAL against FLOWING, and the one that fooled the formula on loud calm masters. Dropped.
- *Fixing only the onset threshold*: would not remove the mastering lift from loudness.

All four ingredients and the swing compare a track with itself or are ratios, so a gain change leaves them unchanged. The tempo stage's onset picking is already relative to the track's own envelope.

**Headroom.** The sum is passed through a soft knee before scaling to 100: linear up to 0.7, then compressing so that a raw score of 1.3 reaches 100. The probe pinned Duality at 100 for most of its length; the knee keeps differences visible among the most intense tracks. The exact knee is set in implementation against the probe's most intense songs.

**Silence.** A part whose energy is zero scores 0 directly, before the swing, so the swing cannot lift it.

**Version.** `INTENSITY_VERSION` goes to 2. The existing re-measure path (tracks with no intensity at the current version) handles the rest; no migration.

## Risks / Trade-offs

- [The weights were chosen on the same 160 songs they were scored on] → Before shipping, run the probe on a fresh sample of 160 and check the same comparisons hold within a few points.
- [Percussive share is the most expensive ingredient: two median filters per frame over 64 bands] → It works on the 64 bands, not the full spectrum. Measure the analysis pass on 100 tracks before and after; accept up to 20% slower.
- [Tracks with little high-frequency content but strong drums (dub, some hip-hop) lose some brightness points] → Percussive share and fluctuation carry them; check a few in the fresh sample.
- [Every track is re-measured once] → Same path that added intensity; it runs in the background and shows progress.
