# Design

## Context

See proposal.md for motivation. One component, `IntensityShape` in `curria-gui/src/ui/shape.rs`, draws every shape. Each caller passes `played` (how far the song is, or nothing) and a `Progress` style. The differences come from the callers: the set's picture, the set's rows and New songs pass no position, and only song details and the player bar choose `Progress::Dimmed`.

`Player::playhead` already answers only for the loaded song, playing or paused. The set panel already redraws whenever the state changes.

## Goals / Non-Goals

**Goals:**
- A screen cannot forget to show progress, and only the set's picture shows it differently.

**Non-Goals:**
- One size for every shape. Heights keep suiting their layouts.
- Playing from a shape in New songs.

## Decisions

**One style, so `Progress` goes.** Dimming follows from the position alone: with one, the part after it is dimmed; without one, nothing is. The set's picture is the one exception, with its own render method rather than a setting each caller chooses. A setting with a single value would only let screens drift apart again.

**The shape finds the position itself.** `IntensityShape` takes the song and the state, and asks the player where the song is, in place of a `played` value from each caller. Fixing only the three callers that pass nothing was considered, but the next new screen could make the same mistake.

**The line and dimming, not the line alone.** The line alone would keep every colour comparable, but shows progress less clearly. The user chose dimming, except in the set's picture.

**In the set's picture, the line alone.** The picture is for seeing the shape of the whole set, so every song in it keeps its full colour. The user chose this after first planning to dim the loaded song there.

**One pair of times on the set's picture.** The pointer's line takes the times while it is on the picture, so two pairs never overlap. The playing song's shape reports where it painted its line, and the times are painted there, rather than working out the place a second time from the layout.

**The dimming stays at its present 38% opacity, one value for every size.**

## Risks / Trade-offs

- [A song that has just started is almost all dimmed, and may look faint in a set's small rows] → Accepted by the user. Screenshots show how it looks at both window sizes.
- [Equal intensity no longer always has an equal colour] → Only in the part of the loaded song still to come, and the spec says so.
