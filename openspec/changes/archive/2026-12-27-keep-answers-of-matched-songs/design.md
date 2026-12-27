# Design

## Decisions

### The hidden song's own answer stands
Where both copies are rated for a tag, the hidden song's rating stays: it is what the song is promised to return with. A suggestion is not an answer, so it gives way to a rating.

### Ratings move with their history
Undo reads the label history, so a rating without it could not be undone. Suggestions are not moved: the model makes them again.

### Mean embeddings are kept, not made again
Nobody can listen to a hidden song again, as its file may be gone. An old embedding compared with a new one can fall under the likeness bar, which leaves the pair unclear, but is very unlikely to rise over it by chance.

### Positions in a set are only an order
A set that held both copies loses one row and keeps a gap. `places_of` counts the songs ahead instead of reading the position.
