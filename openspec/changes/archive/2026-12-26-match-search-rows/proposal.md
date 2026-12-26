# Proposal

## Why

A search lists its name matches in rows unlike the library's: no play button, intensity, tempo, key or add button. Sound results use the library's rows, but a third line of text is cut off in each, and in a narrow list the length and add button run off the edge.

## What Changes

- Song name matches use the library's row and columns, with the type, Song or Set, in place of tags. They can be played from the row.
- Set name matches use the same columns, leaving blank what a set does not have.
- Sound results stay two lines high: the likeness joins the artist's line. The rest of the reason moves to the song details panel.
- Song lists leave out columns when narrow, so the rest always fits: BPM first, then Key, Tags and Intensity.
- On a short window, fewer than five name matches are listed so a sound result is still in sight.
- The Library and tag screens have no + or − buttons, as no set is selected there. Beside an open set they stay.
- "What comes next?" and its narrowing leave the Library, and show only beside an open set.
- The Suggestion column goes from song lists, with the suggested tags shown among a song's own. Suggestions stay in the song details and a tag's Suggestions tab.
- Beside an open set, name matches use the narrow suggestion rows and keep how they fit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `library-screen`: how name matches and sound results look, which columns show when narrow, and how many names show on a short window.
- `desktop-app`: no suggested tags in the table, and where a hit's full reason is.
- `song-details`: the panel says why a search found the song.
- `journeys`: name matches beside a set look like suggestions, and suggestions appear only there.

## Impact

- `curria-gui`: `ui/name_matches.rs`, `ui/song_list.rs`, `ui/narrow_song_list.rs`, `ui/library_screen.rs`, `ui/song_details.rs`, `state/search_reasons.rs`, `state/search.rs`.
- Personal tag and sound tag screens share the song list, so their narrow columns change too.
- Build after `add-media-keys`: playing a name match has to say which list it was played from.
