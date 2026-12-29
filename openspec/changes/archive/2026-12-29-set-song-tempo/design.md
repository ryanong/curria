# Design

## Context

`ShownTempo::of(file_bpm, measured)` decides the BPM shown. `tracks.bpm` holds the file's BPM and every sync overwrites it. Two readers skip the shown tempo and take the strongest candidate from the feature record: `LoadSongTraits` (set suggestions) and `SearchFilters::matches`. `MeasureTempo` runs over the library after each update, with file BPMs as votes. The panel shows tempo as a plain `fact` in `song_details.rs`.

This change follows `correct-intensity-level`, after which intensity is worked out from the shown tempo when songs are read.

## Goals / Non-Goals

**Goals:**
- One stored value that every reader of tempo sees, with nothing to recompute.

**Non-Goals:**
- Changing a BPM that Music already has. Those writes stay limited to songs without one.
- Setting key, or several songs' tempo at once.
- Beat positions. Tapping gives a tempo, not where the beats fall.

## Decisions

**Its own table.** `chosen_tempos (track_id PRIMARY KEY, bpm, chosen_at)`. Writing to `tracks.bpm` would lose the original and be overwritten by the next sync. "Chosen" rather than "set" in code, since a set is a playlist here. The table joins the list in `carry_over_answers.rs`, so the tempo follows a song that is matched to a new file.

**`ShownTempo` decides, readers ask it.** It gains the chosen tempo as its first choice, and says when the tempo was chosen so the panel can offer "Use original". Intensity and sorting then follow without further work.

**Suggestions and search use the chosen tempo, and are otherwise unchanged.** Both keep the computed tempo when none was chosen. Moving them to the shown tempo entirely would change results for every song, which is not asked for here. Half and double time already count as alike in suggestions, so correcting 142 to 71 mostly changes them through intensity.

**One service, `ChooseTempo`.** It sets or clears the tempo for a song and its copies (by `SongKey`) and updates any waiting `SetBpm` change, in one transaction.

**A chosen tempo votes.** It replaces the song's file BPM as a vote, and counts even if curria wrote the song's BPM, because the user confirmed it. It is left out of the agreement check, which is about files. Votes are read at the next update, as today.

**Tapping is a small type with no clock of its own.** `TapTempo::tap(at: Instant)` returns the BPM from the fourth tap: beats between the first and last tap over the time between them. Averaging over the whole run evens out uneven taps better than using the last gap. Taking the time as an argument makes it testable without waiting.

**The T key works while the field has the cursor.** The field takes digits only, so T is free. The binding applies only inside the tempo editor, so it does not clash with the answer keys in New songs.

**After saving**, the worker answers with the song as listed now, and the app rereads the open list, the details, and the set's suggestions, as it does after a rating.

## Risks / Trade-offs

- [Two different songs with the same title and artist would share a tempo] → The same rule already decides which songs are copies elsewhere.
- [The user taps half or double time] → The field shows the number before saving, and it can be typed over.
- [Music and curria can show different BPMs] → Setting a tempo never writes without asking, and "Use original" shows what the file has.

## Migration Plan

The migration only adds a table.
