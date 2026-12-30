# Design

## Decisions

### Each graph draws its own line
Every graph is an `IntensityShape`, so the line is drawn there, from the pointer's place when it paints. Nothing is stored, and a graph covered by a menu shows no line.

### No line where a click does not play
In the New songs list a click on a graph opens the song. Its graphs have nothing to play, and so no line.

### The times stay on the graph
Near either end there is no room for a time on its outer side. The two times then stop at the graph's edge, still in order, and the line passes behind them.

### The player's Undo goes with Add tag
It only took back a tag added in the player. Tags added elsewhere have their own Undo.
