# Proposal

## Why

The search box ranks only by sound. A song typed by name can miss the top 50, a song not analysed yet can never be found, and a misspelt artist finds nothing. The search area is also cluttered: filter chips, a "Looking for" pill and a Results heading crowd the box.

## What Changes

- Search matches names as well as sound. A song matches by title and artist; a set matches by its name.
- Name matching forgives typos: none in words of 1–3 letters, one in 4–7, two in 8 or more. Accents, case and punctuation are ignored. Every typed word must match. Exact matches rank above typo matches; sets win ties.
- Name matches include songs that have not been analysed.
- A `-word` that is not a tag leaves out names containing it, matched exactly, not with typos. A `-TAG` and the tag filter apply to name matches too.
- The search box has an All | Name | Feel switch, with counts on Name and Feel. All shows a NAMES block (top 5, "+N more") above the SOUNDS LIKE results; Name shows every name match; Feel shows only sound results. The switch returns to All when the app opens. With no name match, All looks like Feel.
- Beside a set, name matches ignore fit, show how they fit, mark songs already in the set, and leave sets out. Sound results are still narrowed by fit.
- The search area is slimmer: the All / Untagged / Not in a set chips move behind a Filters button, and that All becomes "Every song" so it is not confused with the switch, the "Looking for" pill and Results heading go, and what leaving out did is a chip that says it for each section.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `semantic-search`: adds name matching, its typo rules, leaving out in names, and changes what the screen says about leaving out.
- `library-screen`: adds the All | Name | Feel switch, the NAMES and SOUNDS LIKE sections, and the Filters button.
- `journeys`: name matches beside a set ignore fit and may already be in the set.

## Impact

- `src/search/`: a name matcher over tracks and sets, run with or without embeddings; search results carry name hits beside sound hits.
- `curria-gui/src/ui/toolbar.rs`, `library_screen.rs`, `song_list.rs`: the switch, two sections, Filters button.
- `curria-gui/src/state/` (`search.rs`, `mod.rs` `rebuild_shown`): name hits bypass `Comparison::within_search`.
- A typo-distance dependency (`strsim`, already in the lock file) and accent folding.
- Design: `Search E` on the Curria unified canvas.
