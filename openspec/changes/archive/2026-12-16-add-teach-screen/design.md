## Context

`SuggestCandidates` returns up to 20 songs nobody has rated for a tag, closest to its examples first. `CandidateQueue` steps through them with accept, reject and skip.

## Goals / Non-Goals

**Goals:**
- The user never touches the mouse, and never waits for the next song.

**Non-Goals:**
- A cleverer choice of songs. Closest first is what exists and has been measured.

## Decisions

**The ten songs are fixed when the run starts.** Answers retrain the model in the background, and choosing again mid-run would change "up next" under the user.

**Answers are saved one at a time.** Stopping after four keeps four. Clearing one withdraws it through the rating history, so it is also undone for training.

**Any song can be returned to, in place of step-by-step undo.** The user corrects the song they mean, not whichever came last. Changing an answer withdraws the old one first, as the history only reaches one rating back.

**The list beside the song never reorders.** Separate lists for answered and coming songs moved songs around on every answer, which made them hard to find again. This departs from the drawn design.

**After an answer comes the next song without one.** Songs further on come first, then those left behind. A skipped song was passed on purpose and does not come up again, but can be returned to.

**Copies of one song are asked about once.** The library is expected to hold duplicates, and the closest song to a song is its copy. The answer applies to the copy that was played; the others stay unrated.

**Keys are handled by the screen, not the buttons.** They work wherever the focus is, as there is no text field here.

**A missing file is skipped with a note.** Stopping the run for one song would lose the rhythm.

## Risks / Trade-offs

- [Closest first mostly gives Yes answers, which teaches little about the edges of a tag] → Accepted for now. The readiness spec already guards against a tag narrowing.
- [Fewer than ten songs are left] → The run is as long as what there is, and says so.
