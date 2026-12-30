# Proposal

## Why

350 of the library's 999 songs show no BPM. On songs whose tempo is known, half of what is hidden turns out to be right: the cutoff for a beat is too strict for calm music, and a song is left blank when curria cannot choose between half and double time. A blank also does not say whether a song has no beat or curria was unsure.

## What Changes

- Songs with a weaker beat get a BPM. The cutoff for a beat drops from 0.30 to 0.10.
- Intensity helps choose half or double time where the beat is weak, or where the two ways of choosing disagree. Those songs no longer go blank.
- A BPM curria is not sure of is shown as an estimate, `~66`, everywhere a BPM is shown. Estimates shown today without a mark gain it.
- A song with no beat strong enough to count shows `∞` instead of nothing, which song details spell out as `Ambient`. Slow songs show their BPM like any other.
- Estimated BPMs can be written to Music, offered separately from the sure ones and only once approved. They stay marked as estimates in curria afterwards.
- When the user sets the tempo of a song whose BPM curria wrote, curria can offer to correct it in Music. A BPM curria did not write is never replaced.
- How well songs fit beside each other in a set uses the BPM shown.

Not included: filtering by BPM, which waits for a wider change to filters; any change to how intensity itself is mixed; telling instruments apart to find the beat; a "slow" label.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `song-tempo`: estimates are marked, songs with no beat show Ambient, intensity takes part in choosing half or double time, and written estimates stay estimates.
- `settings-screen`: sure and estimated BPMs are offered to Music separately.
- `library-sync`: a BPM curria wrote can be corrected in the home once approved.

## Impact

- Library: `src/features/` (the beat cutoff and the features version), `src/song_tempo/`, `src/sets/song_traits.rs`, `src/catalog/` (waiting changes, approval and the Apple Music write), and one migration.
- `curria-gui`: `state/track_row.rs`, `track_column.rs`, Settings, song details, the player bar and every song list.
- Every song is analyzed again at the next update, because weak beats were not kept.
- Tag suggestions may shift, since they use the same beat measurements. The user accepts this. Trained models stay usable.
