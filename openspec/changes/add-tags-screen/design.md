## Context

A tag exists when at least one song has a row for it. There is no table of tags. Readiness verdicts already hold everything the list needs, and training playlists are already a use case.

## Goals / Non-Goals

**Goals:**
- A new tag is useful within a few minutes, and the user knows how far along it is.

**Non-Goals:**
- Renaming, merging or deleting tags. Each needs a decision about history and training playlists.
- Choosing a tag's colour.

## Decisions

**A tag still begins with its first song.** Creating one needs at least one Yes or Partly, or a playlist. A tag with no songs could not be searched, suggested or trained, and would need a table of its own.

**Answers are held until Create or Finish later, then saved together.** Both keep them. Saving each one as it is given would create the tag while the user can still change its name.

**The closest songs come from text search on the description.** It is the existing search, so a tag can be taught before it has any example. Already answered songs keep their place in the list, so it does not jump while the user works.

**The bar counts only Yes.** Readiness counts clear examples only, so a bar that Partly filled would reach the end without the check starting. A full bar says there is enough to check, not that the tag is good.

**Status words come from the verdict.** "Just started" below the minimum number of examples, "Still learning" when not ready, "Reliable" when ready. Recall and precision are put as "it found 39% of your LYRICAL songs, and 70% of its picks were right".

## Risks / Trade-offs

- [The description finds poor songs, so the user answers mostly No] → They can change the description at any time, and the answers so far are kept.
- [Curria says more examples will not help, as it does for LYRICAL] → The screen says so instead of asking for more answers.
