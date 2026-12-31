# Design

## Context

See proposal.md for motivation. Today a sound tag is a row in `sound_tags` naming a term of `vocabulary.toml`, which holds the term's group and threshold. `SoundTags` (`src/sound_tags/membership.rs`) looks every term up there, and `cache_term_embeddings` encodes the whole vocabulary once. Members, switches and genre writes already work by name, so they carry over.

The GUI has two places: `SoundsScreen` (the vocabulary, with a preview), also used as the import review's third step, and `TagSongs`, which shows a saved sound tag's Songs and Suggestions in the same table as a personal tag's.

Clickable preview, with real likeness, intensity, keys and tempos: https://claude.ai/artifact/RW8ye93PfF4EeGddJuaPS6. It is a drawing, not code to copy. Its logic was tested in code; its look was approved by the user on 2026-12-30.

### What was measured

On 2026-12-30, on a copy of the user's library (1,000 songs heard by MuQ-MuLan), with `vet_sound_terms`. Results were judged from titles, genres and tempos, not by listening.

| Phrase | Spread | Likeness of about the 100th song | Closest songs | Verdict |
|---|---|---|---|---|
| four on the floor kick | 0.286 | 0.25 | House, amapiano and gqom, 112 to 128 BPM | ships |
| deep sub bass | 0.457 | 0.36 | House and tech house | ships |
| tribal drums | 0.284 | 0.14 | Hand drums and taiko | ships |
| piano house | 0.372 | 0.27 | House at 122 to 125 BPM | ships |
| female vocal | 0.317 | 0.35 | Mostly vocal songs, one choir | replaced: the user finds "female vocals" works much better |
| female vocals | 0.327 | 0.33 | The same five songs closest | ships |
| ambient drone | 0.292 | 0.20 | Singing bowls, drones | ships |
| breakbeat | 0.228 | 0.26 | Hip-hop, gqom and dubstep, then house | borderline |
| analog synth pads | 0.318 | 0.16 | Calm music in general, classical too | borderline |
| shuffle groove | 0.168 | 0.20 | A loose mix | dropped |
| rolling bassline | 0.156 | 0.23 | Jazz and world music | dropped |
| chopped vocal samples | 0.226 | 0.15 | Rap and a cappella | dropped |
| acid synth line | 0.194 | 0.07 | A recording of wind mantras; an acid house mix fourth | dropped |

Listening on 2026-12-31, the user found that songs less than 20% alike stop matching. "tribal drums" therefore ships at 0.20, with 59 songs above it, instead of the 0.14 that gave about 100.

The user listened and confirmed the six lines on 2026-12-31: four on the floor kick 0.25, deep sub bass 0.36, tribal drums 0.20, piano house 0.27, female vocals 0.33, ambient drone 0.20.

Two conclusions:
- One likeness cannot serve as the line for every phrase.
- Spread does not show whether a phrase finds the right songs: "acid synth line" and "rolling bassline" pass the 0.15 limit.

## Goals / Non-Goals

**Goals:**
- One kind of sound tag, whether typed or suggested.
- Browsing first: opening a tag shows music, not settings.
- No genre the user typed is ever lost to a sound tag's name.

**Non-Goals:**
- Warning that a phrase works badly. No measurement tried tells good from bad, so the user judges by listening.
- Carrying over sound tags saved before this change.
- Keeping lines when the listening model changes. Likeness from another model is not comparable, so that change will have to deal with them.

## Decisions

**The line is a likeness, stored with the tag.** `sound_tags` gains `threshold REAL NOT NULL`. A likeness lets new songs join on their own; a number of songs would push old ones out as new ones arrive. The line stands at the likeness of the last song above it, so songs exactly as alike are above it too. The migration recreates the table empty.

**The vocabulary becomes suggestions.** `vocabulary.toml` keeps six entries of text and threshold, without groups, and is read only when a suggestion is opened. After saving, the tag's own row is the only source, so a new release cannot move a saved line.

**A phrase being tried is not stored.** The query worker, which already holds the text encoder for search, encodes it and keeps the vector in memory. It is stored in `sound_term_embeddings` when the tag is saved. `cache_term_embeddings` then covers saved tags and suggestions only.

**The GUI moves the line without asking the library.** The library answers once with every shown song's likeness and switch, most alike first. The line, the count and the graph are then worked out from that list in the state, so dragging stays smooth. Saving sends the phrase and the threshold.

**Names already used as a genre are refused.** Write-back owns the tokens that name a tag, and drops them from songs without it. A sound tag "house" would so remove `House` from songs below its line. Alternatives:
- *Own only the tokens curria wrote:* the files do not say who wrote a token, so it would need a record for each song and file.
- *Take the genre over as switches:* it would fill the sound tag with songs chosen by genre, not by sound.
- *Refuse the name:* simple and safe, and another phrase is easily found. **Chosen.**

Names holding `;`, `,` or `/` are refused because genres are split there.

**The first line is where likeness levels off.** Among the closest 10% of the songs, it is the sharpest bend: where likeness is furthest below a straight line from the first of them to the last. Task 1.4 compared it with the closest 5% on 18 phrases over 1,000 songs. The closest 5% is always 50 songs, and for "singing bowls" reaches a dance track at 16%. The bend gives 10 to 33 songs, and for "singing bowls" 14, down to 25%. The user chose the bend on 2026-12-30. Over the closer half of the library the bend finds the slow fall of all songs instead, 51 to 143 of them, so it is looked for in the closest 10% only. On 2026-12-31 the user found that songs less than 20% alike stop matching, and chose that the line never starts below 20%. Of the 18 phrases this moves only "solo piano" and "string quartet", which levelled off at 10% and 9%. The user can still move the line lower.

**The import never leaves for a sound tag that exists.** Opening the tag would lose the choices made in the review, so the sounds step says the user already has it. The user chose this on 2026-12-31.

**Making and adjusting are one view; browsing is another.** Songs and Suggestions stay in `TagSongs`. Making and adjusting share a new view with the graph and the line. An earlier draft put all of it in one list; the user wanted Suggestions as its own tab, and browsing without controls.

**The list offers no Yes and No while the line moves.** Answers apply at once and the line only when kept, so mixing them would make Cancel unclear.

**The sidebar replaces the list of saved terms.** `Area::Sounds` (⌘4 and the + beside Sound tags) becomes the page for a new sound tag. The import review shows the same page and returns to its start after each save.

## Risks / Trade-offs

- [A phrase finds the wrong songs] → Nothing is tagged before saving; the songs beside the line can be played.
- [Removing or tightening a tag rewrites many files] → As today: writes are queued, run in the background and report failures. Adjust says how many songs change first.
- [A song synced later has a genre equal to a saved sound tag's name, and loses it on the next write if it is below the line] → This can happen today. It is left as it is, and noted here.
- [The graph and the heading leave little room at 960×600] → The spec asks for six songs; the graph is made lower there.
- [Suggested lines are set on one library] → They are only a start, and the user can move them.
- [The text half must be loaded to describe a sound] → It loads in under a second and is shared with search.

## Migration Plan

One migration recreates `sound_tags`, with a threshold, and empties `sound_tag_members` and `sound_term_embeddings`. Switches stay, as they are kept for good. The user's library has "piano" saved: see the follow-up in tasks.md.
