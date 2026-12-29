# Design

## Context

- A song has a sound tag when its likeness is at or above the term's threshold, unless it was switched by hand (`sound_tag_switches`).
- `SoundTags::songs` returns the songs that have the term and those switched off.
- `TagTabs` and `SuggestionList` hold a personal tag's tabs: fixed order, answers shown before they are saved, and the next unanswered song. The sound tag's page is the same `TagSongs` view without tabs.
- A song's details already suggest sound tags for that one song.

## Goals / Non-Goals

**Goals:**
- The same tabs, keys and list behaviour for both kinds of tag.

**Non-Goals:**
- Training sound tags, or moving a threshold from the answers.
- Suggestions for a sound that is not saved.

## Decisions

### Suggest the near misses
Every song above the threshold already has the tag, so there is nothing to ask about it. The songs just below are where the threshold is most likely wrong. They are listed most alike first, which is also least sure first, as for personal tags.

### Twenty, not a margin
Likeness spreads differently for each term, so one margin would list hundreds for some terms and none for others. Twenty matches the closest songs a personal tag lists. Opening the tab again lists the next ones.

### An answer is a switch
Yes and No store the same switch as the song's details and the Songs tab do, so nothing new is saved and genres are written as usual. There is no Partly, as a song has a sound tag or not. Taking back an answer puts the switch back as it was, which for a suggestion is no switch.

### The same keys
1 is Yes and 3 is No, as for a personal tag, and 2 does nothing. Moving No to 2 would make one key mean two things. S, Backspace and Z are the same for both.

### Undo the latest, clear the selected
Z takes back the latest answer wherever the selection is, and Backspace clears the selected song. One key for both would depend on whether the selected song has an answer.

The open list keeps each change as the song and the answer it had before. Undo puts that answer back: none withdraws the answer, and an earlier one is given again. The changes go when the list does. A change that could not be saved is dropped from them.

Undo selects the song but does not play it, so a slip can be fixed while listening on. Return plays it.

### Skip saves nothing
S moves on as an answer does. Remembering skipped songs would need a new kind of answer, and the user may know next time. It is not a step for Undo, as nothing changed. → is not used, as it jumps in the song.

### Keys are shown where they are used
The line above the songs shows each key with the key mark New songs has. Answer buttons show theirs only on the selected song, the one the keys act on; on every row they would crowd the smallest window.

### The song list learns about its source
`SuggestionList` stays the one list for both kinds. What an answer is and how it is saved depend on the open tag; order, copies, pending answers and moving on do not.

### Copies
Copies are listed once, and not at all when the user has switched the sound tag for any of them, as for personal tags.

## Risks / Trade-offs

- [For a rare sound, the 20 closest may all be wrong] → the likeness is shown, and leaving them unanswered costs nothing.
- [Answers do not make later suggestions better, unlike a personal tag's] → the tab says that an answer changes only that song.
