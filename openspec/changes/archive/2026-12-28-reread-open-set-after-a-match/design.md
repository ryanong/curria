# Design

## Decisions

### Read again at each step, not only at the end
Songs are matched at the end of listening, and learning can take minutes after that.

### Undo goes only when the set has changed
The earlier versions may hold songs the library no longer has, so they could not be saved. When the set is the same, the selection and undo stay.

### An edit asks again
An answer from before the edit would take the edit off the screen, so it is dropped and the set is asked for once more after the save.
