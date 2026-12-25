# Design

## Context

- The GUI's search goes to the query worker, which loads the CLAP text encoder and runs `SearchLibrary::run_with_encoder`, top 50 (`curria-gui/src/workers/query_worker.rs`). Titles and artists are never read.
- The GUI already holds every track in memory (`TrackList`, `ListedTrack` with `track.title`/`artist`) and every set name (`SetPanelState::entries`, `SetEntry { id, name }`).
- Beside a set, `LibraryState::rebuild_shown` narrows search hits with `Comparison::within_search`.
- The library is about 1,000 songs; specs target 10,000.

## Goals / Non-Goals

**Goals:**
- Name matches appear on the keystroke, before or without the sound search.
- One matcher in the library, used by the GUI, tested without a database.

**Non-Goals:**
- Matching tag names, genres, albums or file paths.
- A search index or SQLite FTS.
- Changing how sound results are ranked.

## Decisions

### Match names in the library, run them in the GUI thread
A pure `NameSearch` in `src/search/names.rs` takes the parsed query and candidates (`id`, title, artist or set name) and returns ordered matches. The GUI calls it on the tracks and sets it holds, on every query change, with no worker round trip.

- Why: no I/O, at 10,000 songs about a millisecond. Name hits show while "Searching…" waits on the encoder, and searching works with no embeddings.
- Alternative: run it in the query worker beside the sound search. That ties name hits to the encoder load and the "no embeddings" outcome, which is the problem being solved.

### Word matching
Fold each name once into words: `deunicode` to ASCII (handles ø, æ, ß as well as accents), lowercase, punctuation removed, and the words also joined in neighbouring pairs so "skyburial" meets "Sky Burial". A typed word matches a name word when it is equal or a prefix (cost 0), or within the typo allowance by `strsim::osa_distance` (optimal string alignment: a swap counts as one). A match's cost is the sum over typed words of their best cost; order by cost, then titles exactly equal to the query, then by place (each typed word's best match: title's first word 0, later title word 1, artist 2, summed), then sets before songs, then title.

- Alternative: Jaro–Winkler similarity. It has no clear "one typo" meaning to state in the spec, and it favours shared prefixes too much for artist names.
- Alternative: `unicode-normalization` and dropping marks. It leaves ø and æ unmatched.

### Leaving out and filters
`ParsedQuery` already separates wanted words and `Unwanted`. `Unwanted::Tag` and `SoundTag` remove name matches through the same track sets the sound search uses (exposed for reuse). `Unwanted::Sound(word)` removes names that contain the folded word exactly. The GUI's `TrackList::within_filter` (label filter, Every song / Untagged / Not in a set) applies to name hits as to sound hits.

### Search state holds two sections
`Search` gains `names: Vec<NameHit>` and a `Scope { All, Name, Feel }` that is not saved. `rebuild_shown` builds two lists: names (not passed through `Comparison`, carrying each song's fit and set place when beside a set) and sounds (as today). The song list draws a section header for each that has rows. "+N more" sets the scope to Name.

### Set rows
`SetEntry` gains song count and total length, from `SetRepository::list`, so a set row can show "14 songs · 1:12:40".

### Leaving-out chip
`Interpretation::leaving_out` changes from one string to the word plus what it did to names and to sounds, so the chip can say both.

## Risks / Trade-offs

- [Pair-joining adds false matches for short words] → only join pairs when the typed word is 6 letters or more.
- [Sound words make stray name hits in All] → the NAMES block is capped at five and absent when empty; Feel hides it.
- [Typing fast runs the matcher on every key] → it is synchronous and cheap; if it ever shows, debounce with the sound search's timer.
- [Folding every name on each keystroke] → fold once when tracks or sets load; keep the folded words beside `TrackList`.

## Migration Plan

No schema change. New dependencies: `strsim` (already in the lock file through another crate) and `deunicode`.

## Decisions made while building

- Filters holds Every song, Untagged and Not in a set, all new, beside the existing per-tag choices. Untagged: no personal tag with a fit of Partly or better, and no suggestion. Not in a set: in no saved set. They apply to names, sounds and the plain library list.
- Name matches update as the user types; the sound search still runs on Enter.
