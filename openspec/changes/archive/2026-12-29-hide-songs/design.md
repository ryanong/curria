# Design

## Context

- `tracks.present_in_home` is 0 for a song the last sync did not find. `PRESENT_IN_HOME` is the condition every query uses to leave such songs out, including analysis, listening and training. The code and specs call these songs hidden.
- A sync sets `present_in_home` back to 1 for every song it finds.
- Training fails when a tagged song has no embeddings (`TrainingError::MissingEmbeddings`).
- Recording a sound tag's members compares them with the last ones and queues genre writes for those that joined or left.
- A set's songs are drawn from the same list of tracks as the Library.

## Goals / Non-Goals

**Goals:**
- Hiding changes only what the user is shown.

**Non-Goals:**
- Hiding several songs at once, or copies with the song. Another copy can still be suggested; this can be added if it proves a nuisance.
- Deleting songs.
- Hiding an artist or album.

## Decisions

### Its own mark, not `present_in_home`
A sync would undo a hide made with `present_in_home`, and that flag also stops analysis and training. A `hidden_at` date on `tracks`, empty when shown, is separate from both, and orders the hidden songs latest first.

### Leave hidden songs out where songs are listed, not where they are worked on
Analysis, listening, training, matching and recording sound tag members keep using `PRESENT_IN_HOME` alone. Otherwise a tagged song could lack embeddings and stop training, and hiding a song would take its sound tags out of its file's genre.

What is offered to the user also needs the song not to be hidden: Library, search, next songs, suggestions, New songs and the lists and counts of both kinds of tag. A second condition, `SHOWN`, says both, so each query states which it means.

- Alternative: add the condition to `PRESENT_IN_HOME`. It is one line, and breaks training and genres as above.

### The app's list of songs carries the mark
The set needs hidden songs and the Library does not, and both read one list. Each listed track says whether it is hidden. Lists and counts take only the shown ones, and a set looks a song up among all.

### Confirm all guesses skips hidden songs
New songs does not show them, so confirming everything there must not answer for them.

### Hidden songs has its own screen
Settings is a list of short sections, and the hidden songs may be many. The button opens a screen with the usual song rows and Show again, and a way back to Settings.

### In a set, the menu offers Show again
A hidden song can be right-clicked where it is seen, so its menu has Show again in the place of Hide song.

### Hidden and missing
"Hidden" now means only what the user hid. A song the home no longer has is missing, in the specs and in the code that names it (`hidden_tracks`, `CleanHiddenResults` and so on). A song can be both: it returns from missing still hidden. When a returning song is matched with a new copy, the result is hidden if either was.

## Risks / Trade-offs

- [A list is missed and still shows hidden songs] → one test per list hides a song and looks for it there.
- [The user forgets a song is hidden and cannot find it] → Settings shows the number, and a set marks it.
- [Renaming in the code is wide] → it is its own task, first, with no change in behaviour.

## Migration Plan

One migration adds the column, empty for every song, so nothing is hidden at first. An older version of the app does not open a library with a newer schema; going back means restoring a backup, as for any migration.
