# Design

## Context

Unwanted words already match tag names, ignoring case. Wanted words did not: "still" was only text for the sound model, which knows nothing of the user's tags.

## Goals / Non-Goals

**Goals:**
- A tag's songs lead the results of a search for its name.

**Non-Goals:**
- Finding a tag's name inside a longer description, such as "still piano".
- Listing the tag itself among the results; the sidebar finds tags by name.

## Decisions

### Only the whole of the wanted words
"warm piano" describes a sound even when "piano" is a tag. Unwanted terms may be added: "still -vocals" still puts STILL songs first.

### Groups, not a higher score
The likeness shown stays the true one. Adding to it would show a made-up number, and no fixed amount would be sure to put every tagged song first.

### Suggestions do not count
An unrated suggestion is a guess, and its tag is not shown on the row, so the song would lead for no visible reason. A rejected song is ranked by sound like any other.

## Risks / Trade-offs

- [A tag with more songs than the search lists fills the results] -> that is what a search for the tag asks for.
- [The likeness no longer falls steadily down the list] -> it already may not with unwanted sounds.
