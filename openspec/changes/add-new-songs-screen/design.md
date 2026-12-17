## Context

A song is unrated when no tag on it has a fit. Suggestions are rows without a fit, and each carries whether the model was ready for that tag.

## Goals / Non-Goals

**Goals:**
- A song whose suggestions are right takes one key press.

**Non-Goals:**
- Reviewing songs that already have a rating. Their suggestions appear in the Library player.
- Letting the user choose which key a tag gets.

## Decisions

**New means unrated, not recently added.** It needs no extra storage, and a song cannot slip out of the queue without an answer. Newest additions come first.

**Confirming saves every tag shown.** Yes is 5, partly 3, no 1. The user saw all of them and pressed Confirm, so a no is a real answer, and the song no longer waits because it now has ratings. A tag created later has no row on the song and stays unanswered.

**The list works like a teaching run.** Songs keep their places and show what became of them, so nothing moves while the user works through it. What was confirmed or skipped is remembered only while the app runs; after a restart the list is the unrated songs again.

**Ready suggestions are filled in as yes, unready ones as partly.** Curria already separates the two. Filling in a yes for LYRICAL, which fails its readiness check, would invite the user to confirm a weak guess with Enter.

**The song in front of the user is frozen.** Its suggestions and the user's changes stay put while a background update runs. The rest of the queue refreshes.

**Keys belong to positions on the keyboard.** The toolkit reports characters, not positions, so on macOS the app asks the system which characters the 15 positions produce in the current layout, and again when the layout changes. Tag keys are ignored while the user is typing a name.

**Confirm from the list is refused without suggestions.** Otherwise one click would mark a song as no to everything, unheard.

## Risks / Trade-offs

- [A quick Enter saves a wrong guess as a full rating] → Undo is always visible, and the button names what it will save.
- [Some layouts produce no letter at a position] → Show the tag without a key. It can still be clicked.
