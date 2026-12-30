# Design

## Context

Names are matched on each key. Sounds waited for Return because the first search loaded the text model. On the user's library of 1,000 songs, loading takes about 0.3 s and a search about 15 ms.

## Decisions

**Search 300 ms after the last key**, not on each key. A search is fast enough for each key, but the sounds would change under every letter of a half-typed word.

**Load on the query worker's thread.** It keeps the model already, and the songs are listed before it loads. A thread of its own would save 0.3 s once and need a handover.

**Load only once every model file is here.** Loading downloads a missing file, which would hold up the library. The download worker's report starts the load, at launch or after the last download.

**Search while typing only once the model is loaded.** Otherwise a pause in typing could start that download. Words typed before then are searched as soon as it is loaded. Return works at any time, as before.

**No "Searching…" once the model is loaded.** It would flash and move the list at each pause. The sounds heading has no count until they arrive.

## Risks / Trade-offs

- [NAMES gives up rows when the sounds arrive, now without a key press] → "+N more" and Name still list them all.
- [About 900 MB is held even by a user who never searches] → The app already kept it after one search.
