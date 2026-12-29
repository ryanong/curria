# Design

## Context

Every place that shows a BPM gets its words from `ShownTempo::words`, which adds the ~ when `measured` is set. Nothing else in the app reads `measured`.

## Goals / Non-Goals

**Non-Goals:**
- Changing how tempo is measured, graded, sorted or written to the home.

## Decisions

### Drop the field with the mark
`ShownTempo` loses `measured`, which would have no reader left. The grade stays with the measured tempo, where the check and the writing use it.

## Risks / Trade-offs

- [An estimate can no longer be told from the file's BPM] → accepted by the user. Tempos graded none are still not shown, and a later screen for songs whose file and measurements disagree can say where a BPM came from.
