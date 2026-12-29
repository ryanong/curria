# Design

## Context

`features::intensity::estimate` scores each of 60 parts from ingredients in `intensity_ingredients.rs`, and `IntensityRepository` stores the result as JSON. Two places read it: `ListTracks::with_details` and `SongTraits` (`src/sets/song_traits.rs`).

The shown tempo (`ShownTempo::of`: the file's BPM, else a measured tempo that is sure or an estimate) is not known during the analysis pass. `MeasureTempo` runs over the whole library afterwards and uses neighbouring songs' votes, and a file BPM can change at any time.

## Goals / Non-Goals

**Goals:**
- One place that turns a measured curve and a tempo into the intensity every screen uses.
- The graphs approved by ear in the 38-song batch, reproduced.

**Non-Goals:**
- Changing how a part is scored within its song. Smoothing and removing the loudness swing were both tried, and flattened Down the Road, whose graph is right today.
- Using key, chords or tension. Tension can be a personal tag.
- Changing the tempo measurement.

## Decisions

**Correct when reading, not when analyzing.** The stored curve stays as measured, and the level is applied when songs are read. A tempo change then shows at once and never needs the audio. Storing the corrected curve would mean rewriting it from every place that can change a tempo.

**Store the level's ingredients with the curve.** Three nullable columns on `intensity_curves`: the mean over the parts of the percussive ingredient, the same for onsets, and the crest factor. Keeping the crest factor here too means the level never depends on whether the feature record is current. `INTENSITY_VERSION` goes to 4 so every row has them; rows at older versions are never read. The feature record's `hpss_ratio` is a different measure of percussiveness, so it cannot stand in and avoid the re-measure.

**The level:**

| Ingredient | 0 at | 1 at | Weight |
|---|---|---|---|
| Onsets (mean of parts) | 0 per second | 8 per second | 0.35 |
| Density (crest factor) | 20 dB | 9 dB | 0.25 |
| Percussive (mean of parts) | as today | as today | 0.20 |
| Shown tempo | 70 BPM | 130 BPM | 0.20 |

Without a tempo, the other three are summed and divided by 0.8. The sum goes through the existing `bend` and is scaled to 100.

Starting the tempo scale at 60 BPM (to 125) scored slightly better on STILL (94.7% against 93.8%), but it is not what was approved by ear.

**Moving the curve.** With `m` the measured mean and `t` the level, each sounding part `c`:
1. moves to `c + t - m`;
2. if that is below 10, becomes `10 * exp((x - 10) / 10)`, so nothing is cut off;
3. when `t > m`, is averaged with `c + (t - m) * (100 - c) / (100 - m)`, which raises a part less the closer it is to the top. Moving every part equally turned Utero II's ending red; using this alone flattened Middle Eastern Promises;
4. is clamped to 0 to 100.

A silent part stays 0. A sounding part measures at least 0.1, so 0 always means silence; before, a very quiet one could measure 0 and would have been left behind when its song was raised. The mean may end a point or so from `t`; the overall intensity is still the mean of the parts shown.

**Shape in code.** A `MeasuredIntensity` holds the curve and its level ingredients, and `measured.at_tempo(Option<f64>)` returns the `IntensityCurve` the app uses. The repository returns `MeasuredIntensity`, so no caller can show an uncorrected curve by accident.

`SongTraits` takes its tempo from the feature record (`primary_tempo`), not the shown one. It must look up the shown tempo for intensity, or suggestions would compare different graphs from those on screen. Its own tempo comparison is left as it is.

## Risks / Trade-offs

- [The weights were chosen on the same library and songs they were checked on] → The last batch included 10 songs picked at random, and the graphs looked right. More wrong songs can be judged the same way.
- [A wrong tempo now makes a wrong intensity] → Correcting the BPM corrects the graph.
- [STILL against FLOWING is 0.8 points worse than today] → Accepted for the better graphs; the 60 BPM scale is the first thing to try if calm songs look wrong.
- [Density is partly mastering: a heavily limited song reads as fuller] → It is a ratio, so volume alone still does not count. Its weight is a quarter.
- [Known misses: Duality stays yellower than it feels, and Kordelio stays at 77] → Left alone rather than bending the formula around them.
- [Graphs are missing until each song is measured again] → As with the last two intensity versions.

## Migration Plan

The migration only adds columns. The next update measures every song's intensity again; features are untouched.

## Reference values

Overall intensity in the approved batch, for checking the implementation (within 1 point at the same shown tempo):

| Song | Tempo | Overall |
|---|---|---|
| Ole | 93 | 55 |
| Silver Morning Sun | 105 | 45 |
| Pau | 108 | 74 |
| Down the Road | 111 | 61 |
| Bosque Catedral | 80 | 51 |
| Utero II | 71 | 41 |
| Middle Eastern Promises | 120 | 71 |
| No Title Yet | 122 | 78 |
| Ngijabule Ngijule | 126 | 68 |
| Countless Roads | none | 29 |
| Revival | 65 | 51 |
