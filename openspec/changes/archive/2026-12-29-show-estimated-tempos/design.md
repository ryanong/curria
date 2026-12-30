# Design

## Context

- `features/tempo.rs` returns no candidates when `beat_confidence` is below `PULSE_THRESHOLD` (0.30), so the weak beats it heard are not stored.
- `MeasureTempo` works on stored analysis: it chooses half or double by onsets per beat and by a vote of similar songs, and gives none when they disagree.
- `MeasuredIntensity::at_tempo(None)` already scores a song without tempo, and intensity is worked out from the shown tempo whenever a song is listed.
- `LoadSongTraits` takes BPM from the analysis rather than the tempo shown, unless the user set one.
- `written_bpms` holds the BPM curria wrote, but not its grade. `BpmsToOffer` skips any song that has a BPM.

What was measured on this library, against tempos from files and from the user. Right means within 2 BPM or 3%:

| Beat confidence | Songs | Strongest candidate | With intensity |
|---|---|---|---|
| 0.20 to 0.30 | 20 | 12 | 17 |
| 0.10 to 0.20 | 16 | 8 | 15 |
| below 0.10 | 17 | 2 | 5 |

Where the two ways disagree, 12 songs, each is right on 6 and intensity on 8. The user then checked by ear 10 STILL songs between 0.10 and 0.30, which have no BPM in their files: 9 were right and one, The Calling of the Bird Tribe (0.11), is ambient.

## Goals / Non-Goals

**Goals:**
- One value that says what to show for a song's BPM: a number, an estimated number, Ambient or nothing.

**Non-Goals:**
- Finding a tempo from intensity alone. It was within 5 BPM on 59 of 217 songs.
- A cutoff that depends on how calm a song is, or on scrambling its rhythm. Neither did better than 0.10 for every song.
- Judging hits and ringing notes separately. It made the choice of half or double no better, 151 to 154 of 164 against 154.

## Decisions

### Lower the one cutoff
`PULSE_THRESHOLD` becomes 0.10 and `features::VERSION` goes up, so the next update analyzes every song again. Search and the classifier follow the new cutoff.

- Alternative: a second list of weak candidates kept from the classifier. The user does not mind suggestions shifting, so it is not worth two meanings of a beat.
- Models are checked against the listening version and the feature layout, neither of which changes, so they stay usable.

### Intensity suggests a tempo by a fixed line
The intensity without a tempo gives a likely BPM, and the reading nearest to it in octaves wins. The line is 58 BPM at intensity 0, doubling every 74 points of the whole-track level (`LevelIngredients::level(None)`), fitted to the 217 songs with known tempos. It is a constant in `song_tempo/`, beside the other octave rules, and `TEMPO_VERSION` goes up.

- Alternative: fit it to each library. A small library would have too few known tempos, and the user's corrections already count through the vote.

### Which way chooses
- Confidence 0.30 or more: onsets per beat and the vote, as today. If they disagree, intensity decides and the grade is estimate.
- 0.10 to 0.30: intensity chooses among the strongest candidate, its half and its double, within the range of tempos analysis considers. The vote is left out: it was right on 28 of 36, against 32.
- Below 0.10: none.

### One pass each
`MeasureTempo` reads `at_tempo(None)`, never the shown intensity, so a tempo cannot feed back into its own choice.

### What is shown is one type
`ShownTempo` gains whether it is estimated. A song's shown BPM becomes a tempo, Ambient or unknown, worked out in `song_tempo/` from the chosen, file, written and measured values, so lists, details, the player bar and sorting cannot differ. Ambient needs a measured grade of none on a song at least as long as one beat window (12 s).

### Written estimates
`written_bpms` gains `is_estimate`, false for rows already there. The file's BPM is curria's own only while it equals the recorded one. `HomeChange::SetBpm` gains whether it is an estimate and which BPM it replaces, both absent in changes already waiting. The Music script checks the BPM is still missing, or still the replaced one, before it writes.

### Fit uses the shown tempo
`LoadSongTraits` takes every BPM from the shown tempos, as it already does for intensity.

## Risks / Trade-offs

- [About 1 in 10 estimates is wrong] → marked as estimates, never in the sure offer, and correctable in Music afterwards.
- [The cutoff and the line were chosen on the same songs they were tested on] → the user's check by ear used other songs.
- [Music and DJ apps show a written estimate as an ordinary BPM] → said where it is offered.
- [Some songs called Ambient have a beat a listener can follow, such as Minuet for a Cheap Piano at 80] → the user's tempo replaces it.
- [∞ does not explain itself] → song details say Ambient in its place. A wave was not used because it looks like the `~` of an estimate.

## Migration Plan

One migration adds `is_estimate` to `written_bpms`. Until a song is analyzed again it keeps the tempo it has; `MeasureTempo` runs after the pass as it does now.
