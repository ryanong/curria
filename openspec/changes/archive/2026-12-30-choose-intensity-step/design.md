# Design

## Context

`Direction` (`src/sets/next_song.rs`) does two jobs: it narrows suggestions (`Comparison::fits`) and describes name matches (`names.rs`). It splits songs at 6 points of overall intensity either side of the selected song.

In the user's library of 1,000 songs, overall intensity has a median of 47, half the songs lie between 34 and 60, and 90% between 21 and 75.

## Goals / Non-Goals

**Goals:**
- Steps that feel different from each other and still list enough songs to choose from.

**Non-Goals:**
- Changing how fit is worked out.
- Remembering the step between sets or launches. It resets when another set opens, as the direction does now.

## Decisions

**A step aims at a level; it is not a minimum.** With "at least this much", +1 would list nearly everything above the song and best fit would put the smallest lifts first, so +1 to +5 would look alike. Aiming makes each number mean something. The ends are open, so nothing is out of reach beyond them.

**4 points a step.** +5 is then 20 points and +10 is 40, about the distance from a calm song (34) to an intense one (74). At 5 points, +10 from the median song lists nothing; at 3, +10 is only 30 points, hardly "much more". From the median song, 4 points lists about 170 songs at either +5 or −5.

**Within 6 points, reusing `SIMILAR_WITHIN`.** Step 0 is then exactly today's Similar. Neighbouring steps overlap, which suits a measure this rough.

**A new `IntensityStep` type; `Direction` stays.** The step is a whole number checked to be from −10 to 10, and owns `fits(from, next)`, its target and its words. `Direction` goes on describing name matches and no longer narrows. Giving `Direction` a number would mix the two jobs.

**Order stays best fit first.** Until the ranking arrives, songs are ordered by key and then by closeness to the step's target, not to the selected song.

**One tall menu.** It may be nearly as tall as the window, so all 22 lines show without scrolling even at 960×600, where it covers its button. A shorter menu that scrolls opens on its ticked line and hides Any. Any comes first, then +10 down to −10, so up is more intense. The five named steps carry words ("+5 · More intense"); the others show only the number. The button shows the short form ("+5") to leave the song's name room, and its accessibility label says the whole.

## Risks / Trade-offs

- [Fit counts intensity likeness, so songs at a high step show lower percentages, and those nearer the selected song rank a little higher] → The 6-point window limits this to about a tenth of the fit. Revisit if the order feels wrong.
- [Steps near the ends list nothing for songs already very intense or very calm] → The app already says when nothing fits.
- ["Anything calmer" can no longer be asked for in one choice] → The steps overlap, and −10 is open-ended.
