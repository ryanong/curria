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

With several unwanted sounds, a track is judged by the one it resembles most (its highest standardized score).

The user chose half weight and the strongest sound over full weight and the mean, with a blind listening page of both lists for nine queries and these measurements (task 1.1). Ranks are the mean over the top 10, with copies of a song counted once, of 1,011 tracks. A low wanted rank and a high unwanted rank are better.

| Query | Wanted rank, half / full | Unwanted rank, none / half / full |
|---|---|---|
| flowing and ethereal -vocals | 23 / 66 | 450 / 837 / 938 |
| slow warm piano -drums | 8 / 17 | 839 / 899 / 948 |
| driving percussion -vocals | 10 / 17 | 675 / 906 / 920 |
| dreamy ambient -piano | 10 / 32 | 412 / 660 / 772 |
| energetic dance music -synthesizer | 66 / 214 | 475 / 822 / 955 |
| acoustic guitar -"male voice" | 9 / 30 | 279 / 427 / 632 |

At half weight, the last column is the rank of the top-10 track most like any unwanted sound:

| Query | Wanted rank, mean / strongest | Worst unwanted rank, mean / strongest |
|---|---|---|
| flowing and ethereal -vocals -drums | 10 / 15 | 147 / 355 |
| slow and calm -vocals -piano -strings | 13 / 23 | 16 / 36 |
| deep hypnotic groove -vocals -guitar | 9 / 11 | 376 / 376 |

The mean lets through a track strong in one unwanted sound if it lacks the others.

Alternative considered: subtracting the text embeddings before comparing. It needs one pass but mixes the two meanings into one direction, and cannot correct for their different spreads.

**The displayed score stays the similarity to the wanted words.** It keeps its meaning beside existing results. It may therefore not fall steadily down the list, so the output says the order accounts for unwanted sounds.

**Section search judges unwanted sounds on the whole track.** `--match-section` still picks the best section for the wanted words. Someone who types "-vocals" wants a track without vocals, not a track with one instrumental section.

**A query may hold only unwanted terms.** Tracks are then ordered from least to most like the unwanted sounds, with no similarity displayed. If the only terms are tags there is nothing to rank by, so search fails with a message asking for a description.

## Risks / Trade-offs

- [A vocal track still appears after "-vocals"] → The help text and output say "ranked lower", never "without".
- [A query starting with a minus looks like a command-line option] → Accept hyphen values for the query, with a test that the existing options still parse. If clap cannot do both, document `curria search -- "-vocals"`.
- [The measurements behind the weight are CLAP's own scores] → The user made the choice with both lists to listen to, and the weight is one constant.
