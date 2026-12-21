## Context

`state/next_songs.rs` filters by overall intensity and marks key blends. Each track has an intensity curve and tempo/key from analysis, and CLAP chunk embeddings across the track.

## Goals / Non-Goals

**Goals:** a ranked, explainable next-song list in two modes; one set editor.

**Non-Goals:** automatic set building; learning the user's transition taste.

## Decisions

- **After this song** = weighted sum of CLAP similarity (mean embeddings), intensity-curve distance, Camelot key distance and tempo ratio distance (allowing half/double time). Fit is that score mapped to 0–100.
- **Between this and next ("ends meet")**: compare the candidate's first ~30 s to the selected song's last ~30 s, and the candidate's last ~30 s to the next song's first ~30 s, on intensity level, key and tempo, plus chunk embeddings at those ends. Fit is the weaker of the two joins blended with their mean, so a song that fits only one side ranks low. Alternatives: likeness to both songs averaged, or a midpoint target — rejected by the user; ends meeting matches how DJs mix.
- **Ranking runs in the library crate** as a use case on the query worker, so the CLI can use it later.
- **Intensity filters apply after ranking**, keeping the order.

## Risks / Trade-offs

- [Ends of tracks are often intros/outros of low intensity] → use the mix-in/mix-out windows after the first and before the last 16 bars when the tempo is known.
- [Weights are guesses] → keep them in one table and tune with the user's sets as a check.
