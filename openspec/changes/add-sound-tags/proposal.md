# Proposal

## Why

Personal tags need teaching before they help. Many useful tags describe plain sounds, like tribal drums, a female vocal or piano, which CLAP can already recognise without examples. Sound tags give the user these tags instantly, with no teaching.

## What Changes

- A new kind of tag, the **sound tag**, chosen from a built-in vocabulary of vetted CLAP terms. Each term ships with a threshold we set.
- A song has a sound tag when its CLAP likeness to the term is at or above the term's threshold. Membership is computed, never trained, and applies instantly, to new songs too.
- A new **Sounds** screen. With the search empty it shows the starter vocabulary. Typing filters the terms, each shown with its song count. Free text is not offered. Picking a term shows its songs, and saving makes it a sound tag.
- Sound tags are written to the song's genre the same way as personal tags.
- In search, sound tags behave like personal tags: `-"tribal drums"` excludes them, and the tag filter accepts them.
- Trained tags are called **personal tags** in the UI. The sidebar (see `unified-app-shell`) lists **Personal tags** and **Sound tags**. Sound tags cannot be turned into personal tags.

## Capabilities

### New Capabilities
- `sound-tags`: the vetted term vocabulary, membership by CLAP likeness, exclusion from training and readiness, and genre write-back.
- `sounds-screen`: browsing and searching terms with song counts, previewing their songs, and saving or removing sound tags.

### Modified Capabilities
- `semantic-search`: sound tags work like personal tags in search. An unwanted sound tag excludes its songs, and the tag filter accepts a sound tag. Genre write-back comes from `genre-tags` in `review-import-tags`, which this change depends on.

## Impact

- `src/search` / `src/embedding`: CLAP text encoding of terms and in-memory scoring.
- A vocabulary file shipped with the app (term, group, threshold), plus a vetting script in `examples/`.
- Storage of saved sound tags, and tag listing that tells personal tags and sound tags apart.
- Training and readiness skip sound tags.
- GUI: the Sounds screen, and labels in tag lists.

- A sound tag can be switched off or on for one song by hand, and that choice is kept for good.

## Design reference

"Curria unified" canvas: https://claude.ai/artifact/4gJNrJaLb1HVufBiUSB1vE, boards: Sound tag (`Sounds`), Find a sound (`FindSound`), Import 3 (`ImportSounds`).
