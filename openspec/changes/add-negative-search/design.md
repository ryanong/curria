## Context

Search encodes the whole query with CLAP's text encoder and ranks tracks by cosine similarity to it. CLAP does not represent negation usefully: over the library, the scores for "flowing and ethereal" and for "flowing and ethereal with no vocals" correlate at 0.95, and the second correlates slightly *more* with the scores for "vocals" (0.39 against 0.32).

## Goals / Non-Goals

**Goals:**
- Unwanted sounds move down the ranking, and unwanted tags disappear from it.
- Queries without an unwanted term rank and score exactly as they do today.

**Non-Goals:**
- Guaranteeing that a sound is absent. CLAP's idea of "vocals" is imperfect: it puts LCD Soundsystem's "Us v Them" among the least vocal tracks.
- Understanding "no" or "without" in ordinary wording.
- OR, grouping, or weights chosen by the user.

## Decisions

**A minus counts only at the start of a term.** It must be at the start of the query or after a space, with a word or an opening quote directly after it. "lo-fi" and "Artist - Title" stay ordinary text. An unclosed quote runs to the end of the query.

**A tag name wins over a sound.** An unwanted term that equals a tag name, ignoring case, excludes the tracks with a fit of 4 or 5 for that tag. Unrated suggestions stay, because a guess should not hide a track. This differs from `--label`, which includes suggestions. Search reports which reading it used, so a tag that happens to be called "vocals" is no surprise.

**Unwanted sounds are subtracted from standardized scores.** Raw similarities to different texts have different averages and spreads, so each text's scores are standardized over every track with an embedding, not only the filtered ones. Otherwise adding a tempo filter would change how strongly "-vocals" counts. The ranking score is the wanted score minus half the unwanted score.

Half weight was measured for one term. At full weight the top 10 became less vocal (919 against 819) but gave up more of the wanted sound. How to combine several unwanted sounds has not been measured, so task 1.1 settles it before the ranking is written. The starting point is to subtract their mean, so that adding terms does not drown out the wanted words.

Alternative considered: subtracting the text embeddings before comparing. It needs one pass but mixes the two meanings into one direction, and cannot correct for their different spreads.

**The displayed score stays the similarity to the wanted words.** It keeps its meaning beside existing results. It may therefore not fall steadily down the list, so the output says the order accounts for unwanted sounds.

**Section search judges unwanted sounds on the whole track.** `--match-section` still picks the best section for the wanted words. Someone who types "-vocals" wants a track without vocals, not a track with one instrumental section.

**A query may hold only unwanted terms.** Tracks are then ordered from least to most like the unwanted sounds, with no similarity displayed. If the only terms are tags there is nothing to rank by, so search fails with a message asking for a description.

## Risks / Trade-offs

- [A vocal track still appears after "-vocals"] → The help text and output say "ranked lower", never "without".
- [A query starting with a minus looks like a command-line option] → Accept hyphen values for the query, with a test that the existing options still parse. If clap cannot do both, document `curria search -- "-vocals"`.
- [The weight was chosen from one query and one term, judged by CLAP's own scores] → Task 1.1 tries more queries, and the user listens to the results.
