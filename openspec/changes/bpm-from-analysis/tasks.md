# Tasks

## 1. Storage

- [x] 1.1 Add the migration for `measured_tempo` and `written_bpms`, register it in `src/infra/migrations/mod.rs`, run `UPDATE_SCHEMA=1 cargo test --lib schema_file` and verify `schema.sql` is updated and tests pass
- [x] 1.2 Find out why 69 songs with tempo candidates have a stored beat confidence under the 0.35 cutoff, fix it or record why it is right, and verify with a test on the cutoff

## 2. Octave choice and grading

- [x] 2.1 Pick the strongest candidate's own half or double pair and verify with tests that a 3:4 candidate is never chosen
- [x] 2.2 Implement the range and onset rule and verify with tests at 59, 60–75 (each side of 3.5 onsets per beat) and 75 BPM
- [x] 2.3 Implement the neighbour vote over CLAP embeddings, excluding the song itself, songs without a file BPM and written BPMs, and verify with tests that a written BPM never votes
- [x] 2.4 Grade sure, estimate and none and verify with tests for each scenario in `song-tempo` "Measured tempo graded"
- [x] 2.5 Run the octave step after analysis and listening and on sync when file BPMs change, storing results in `measured_tempo`, and verify with a test that a new file BPM reruns its neighbours

## 3. The check

- [x] 3.1 Implement the leave-one-out agreement check and store its result, and verify with a test that agreement below 95% marks writing unavailable
- [x] 3.2 Run the check on a copy of `~/.curria/library.db` and verify it reports about 95% or higher; if not, stop and revisit the rule before group 5

## 4. Showing the tempo

- [x] 4.1 Add the library function giving a song's shown BPM and whether it is measured, and verify with tests for file BPM, measured, none and written-back BPMs
- [x] 4.2 Use it in the song lists, song details and compare bar, marked with `~`, sorting by the shown value, and verify with the screenshot example at 960×600 and the default size

## 5. Writing to Music

- [x] 5.1 Add `HomeChange::SetBpm` with its waiting-change description, and refusal on homes other than Apple Music, and verify with tests
- [x] 5.2 Set a track's BPM in the Apple Music home through JXA only when it is still 0, record it in `written_bpms`, and verify with an `#[ignore]` test that writes to Music
- [x] 5.3 Add "Write measured BPMs to Music…" to Settings' Library section, with its count, no duplicate queuing and the reason when unavailable, and verify with tests and the `settings` screenshot
- [ ] 5.4 Approve a few BPM changes on the real library, then sync and verify they show unmarked and are left out of the check

## 6. Integration

- [x] 6.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor` and verify both pass
