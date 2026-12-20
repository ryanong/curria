# Design

## Context

CLAP text encoding and in-memory cosine ranking already exist (`src/search`). Track-level mean embeddings are loaded from SQLite. Trained tags come from labels and classifiers. Genre write-back arrives with `review-import-tags`.

## Goals / Non-Goals

**Goals:** instant, predictable sound tags with no teaching; the same results on every run.

**Non-Goals:** user-entered terms, per-user thresholds, converting sound tags to personal tags, section-level matching.

## Decisions

- **The vocabulary is a data file shipped with the app** (term, group, threshold). Term text embeddings are computed once and cached, so the counts shown while typing are just cosine scores over about 10k mean embeddings in memory.
- **Thresholds are set by us, absolute and fixed per release.** Pick each one by checking each term's score distribution and listening across a few varied libraries. Drop terms that don't separate songs. A vetting script in `examples/` reports per-term counts and top and bottom songs. Alternative: library-relative percentiles. Rejected, because counts would shift as the library grows and genre writes would churn.
- **Vet phrases over single words.** CLAP encodes a phrase as one idea, so "tribal drums" is not "tribal" plus "drums". Favour specific phrases ("tribal drums", "breathy female vocal") that match how CLAP's training captions read. Drop terms whose likeness barely spreads across songs (on a 1,011-song library: "tabla", "handpan", "rain"); plain words like "drums" can still separate well, so vet by spread, not word count. Each sound tag is one genre token, never split. Combining two sounds is a search filter, not a new term.
- **Search sees sound tags by name.** The unwanted-term interpreter and the tag filter look up saved sound tag names alongside personal tag names, and use derived membership for exclusion or restriction. Vocabulary terms that aren't saved stay plain CLAP sounds.
- **Membership is derived, not stored as labels.** Store only the saved terms. Compute membership from scores on demand, and keep a snapshot per sound tag so the genre writer can tell which songs joined or left (new songs, or a new release threshold). That keeps sound tags out of label tables, so training and readiness exclude them without extra filters.
- **Genre write-back reuses the genre-tags writer**: the song's tag set used for rewriting is personal tags plus sound tags.

## Risks / Trade-offs

- [Absolute thresholds fit some libraries badly] → vet across varied libraries, and drop terms with unstable distributions.
- [A release that changes a threshold rewrites many files] → treat it like any membership change, through the background queue with progress, and mention it in release notes.
- [Mean embeddings miss sounds that occur only in part of a song] → accepted for now. Section matching is a later option.

## Open Questions

- The initial term list and groups. It can be built during vetting without changing the specs.

## Overrides (added)

- **Per-song switches are stored**, as (term, track, on/off). Membership = likeness ≥ threshold, then overrides applied. Overrides survive re-analysis and threshold releases; the genre writer treats a switch like any tag change. Alternative: off only until the next rescan — rejected by the user.
