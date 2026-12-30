# Design

## Context

Overall intensity runs from 0 to 100, but in the user's library of 1,000 songs it runs from 3 to 88. The colours run from blue at 10 to red at 85.

## Decisions

**Ten equal parts from 10 to 85, not from 0 to 100.** Tenths of 0 to 100 leave level 10 empty and 4 songs at level 1. On the colours' range every level has from 24 to 160 songs, and a level means the same colour everywhere. The library now holds the two ends, so colours and levels cannot drift apart.

**A level is fixed, not measured against the library** (such as its calmest tenth). A song's level then never changes because other songs were added.

**One level at a time.** The menu stays a single choice. Ranges can come later if one level proves too narrow.

**The mark is words, "6 · This song".** The tick already means what is chosen, and both can be on one line.

**The menu keeps its natural height**: 11 lines fit under its button in the smallest window.

## Risks / Trade-offs

- [A song just past a level's edge is left out though it is close] → The next level is one choice away.
