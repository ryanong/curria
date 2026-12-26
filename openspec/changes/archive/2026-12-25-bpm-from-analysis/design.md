# Design

## Context

- Analysis stores, per song, `tempo_candidates` (BPM and strength, strongest first), `beat_confidence`, `onset_rate` and `audio_features.primary_bpm`. The strongest candidate is picked with a log-tempo prior centred on 120 BPM (`src/features/tempo.rs`), which is what turns slow songs into double time.
- Listening stores a CLAP `mean_embedding` per song in `track_embeddings`.
- `tracks.bpm` holds the file or home BPM. Writes to the home go through `HomeChange` waiting changes and `ApproveChanges`; `SetGenre` on the Apple Music home is the model for a one-field JXA write.
- Measured on this library (186 songs with a file BPM, 829 without), on 2026-12-25:
  - today's primary tempo matches the file BPM on 77%; 31 of 34 misses are exactly double, and the right tempo is a candidate in 33 of 34;
  - the range and onset rule alone: 95% of half/double pairs; CLAP neighbours alone: 95%; both agreeing: 97%;
  - with beat confidence at least 0.40, 322 songs without a file BPM are sure; eight tapped by the user, all four kept were right and both wrong ones were dropped.

## Goals / Non-Goals

**Goals:**
- Fix half/double time on the stored candidates, with no new audio pass.
- Grade every measured tempo so that only sure ones can be written.

**Non-Goals:**
- Tempo that changes within a song, or BPM ranges.
- 3:4 and other non-octave confusions (e.g. 117 against 88): left as they are.
- The no-beat cutoff (343 songs found no beat); a later change.
- Search filters and next-song fit keep their current tempo sources.
- BPM writes to file, Rekordbox and Traktor homes.

## Decisions

### Choose the octave after analysis, not inside it
The choice runs as its own step over stored candidates, embeddings and file BPMs, and its result is stored per song with a version. It reruns when analysis or listening of a song changes, and for every song when the pool of file BPMs changes on sync.
- *Alternative*: move the prior's centre inside `tempo.rs`. Simulated at 100 BPM it reached 90%, but it is tuned to one library and needs every song analyzed again. The candidates stay as they are, so the audio-analysis spec is unchanged.

### Only the strongest candidate's own half or double
The pair considered is the strongest candidate and a candidate at twice or half its BPM (within 1 BPM below, 2 above). Choosing any 2:1 pair in the list swapped in unrelated candidates (117 became 88) in a first trial run.

### Range and onset rule
With `slow` the lower of the pair: `slow >= 75` picks slow; `slow < 60` picks double; between them, fewer than 3.5 onsets per slow beat picks slow. These figures come from this library's file BPMs and are constants in one place.

### Neighbour vote
The five songs with the most similar CLAP embedding (cosine), drawn from songs with a file BPM that curria did not write, give the median of their log BPMs; the reading of the pair nearer to it wins. Five was steady: 3 and 9 gave nearly the same results. The song itself never votes.
- *Alternative*: CLAP text prompts ("slow downtempo", "fast dance track"). Untested, and less tied to the user's own music.

### Grading
Sure = rule and vote agree (or no pair) and `beat_confidence >= 0.40`; estimate = a tempo but not sure; none = no candidates, or rule and vote disagree. 0.40 dropped both wrong songs the user tapped and kept the right ones above it.

### The check that unlocks writing
A leave-one-out run over the songs with a file BPM: each song's tempo is chosen and graded with its own BPM out of the neighbour pool, and its sure tempos are compared with its file BPM (within 1.5). Writing is offered while that agreement is at least 95%. On this library it was 111 of 116 (95.7%) on 2026-12-25; four of the five misses are octave disagreements where the file BPM may be the wrong one, and the user accepted that. The check runs with the octave step and its result is stored with it.

### Storage
One migration adds:
- `measured_tempo(track_id, bpm, grade, version)`;
- `written_bpms(track_id, bpm, written_at)`: what curria wrote, so a written BPM read back on sync is shown but left out of the pool and the check.

### Writing
`HomeChange::SetBpm { song, title, bpm }`, queued from Settings for sure songs with `tracks.bpm` empty and no change already waiting. On approval the Apple Music home reads the track's BPM again and sets it through JXA only when it is still 0. Other homes report the write unsupported.

### Display
One library function gives a song's shown BPM and whether it is measured. Song lists, song details and the compare bar use it, mark measured values with a leading `~`, and sort by the shown value.

## Risks / Trade-offs

- [Rules tuned on 186 songs, mostly mp3s from DJ tools] → the leave-one-out check gates writing; the user's taps on Music songs agreed.
- [Neighbours for Music songs are mostly mp3s that may not sound alike] → the vote is only half the decision; disagreement gives none, not a guess.
- [Songs between the analyzer's pulse cutoff (0.30) and the 0.40 floor have a tempo that is never sure] → they show as estimates. Stored confidence and the cutoff were checked to agree: every song with candidates scores at least 0.30.
- [File BPMs follow DJ convention: 70, not 140] → the user accepted the convention; the shown tempo follows it.
- [A wrong BPM written to Music] → written only after approval, only to songs with none, and recorded, so it can be found.

## Migration Plan

The migration only adds tables. The octave step runs after the first update; until then songs without a file BPM show none. Rollback: drop the tables; BPMs written to Music stay, listed in `written_bpms` until then.
