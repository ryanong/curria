# Design

## Context

- `AudioFeatures::camelot` gives a code only when the key is sure. `ListedTrack` carries it as text, and `TrackRow::of` falls back to the file's key, also as text.
- `TrackColumn::Key` sorts that text alphabetically.
- `KeyFit::between` compares measured Camelot codes only.
- The key column is 32 points wide in the open set and the list beside it, 40 in New songs and 64 in the Library. Rows are 44 to 56 points tall, and the title and artist already take two lines.
- `key_name` writes "A min" with sharps only, and is used by analysis tests.

## Goals / Non-Goals

**Goals:**
- One place that reads, writes and orders keys, and one that draws them in a list.

**Non-Goals:**
- Letting keys from files count towards blending or fit.
- Changing the stored key, the search filters or the classifier.

## Decisions

### A key is a value, not text
The library gains a small key type, a tonic and major or minor, that reads Camelot codes and musical keys, writes either, and orders itself round the wheel. `camelot_of` moves behind it. A row holds a key, or the file's words when they cannot be read.

- Alternative: translate the text when drawing. Sorting would still need to read it, so the reading would happen in two places.

### The notation is applied when drawing
Rows do not hold the chosen notation. Each list asks the state for it, so a change shows at once and nothing is reloaded. Sorting does not depend on it.

### Both is stacked in lists
Camelot is on top, since it is what the user mixes by, with the musical key smaller and softer below. "Bbm" is about as wide as "12A", so no column widens.

- Alternative: "8A Am" on one line. It needs about twice the width, taken from titles that are already cut short at 960×600.

### One element draws the key in every list
The set, the list beside it, New songs, the Library and name matches use the same stacked key, given its colour. The other callers of `TrackRow` are checked for a key too.

### Kept in the config file
A `[keys]` section holds `notation`, one of `camelot`, `musical` or `both`; absent means Camelot. It is saved as the sound output is.

## Risks / Trade-offs

- [An older Curria may refuse a config file with a section it does not know] → accepted, as with the sections added before; the section is written only once the user chooses.
- [Two lines look crowded in the 44 to 46 point rows] → check screenshots at 960×600 and the default size, and adjust text size rather than row height.
- [F# and Ebm could as well be Gb and D#m] → one spelling each, so the same key always looks the same.
