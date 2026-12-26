# Proposal

## Why

Opening a personal tag mixes the user's songs with curria's guesses, guesses first: FLOWING lists 703 songs, of which 149 are guesses. The user wants a tag to show the songs that have it, and to judge guesses in a place of their own.

## What Changes

- A personal tag's screen has two tabs. **Songs**, open first, lists only the songs the user has given the tag, fully or partly. **Suggestions** lists the guesses, least sure first, with Yes, Partly and No, as the whole screen does today.
- The sidebar counts a tag's songs without its suggestions.
- In Suggestions, keys 1, 2 and 3 answer the selected song and play the next one from a third of the way in; Z clears an answer. Answered rows stay in place until the user leaves the tab.
- When curria has no guesses for a tag, Suggestions lists the 20 songs that sound most like its Yes songs.
- The "answer songs" and "new finds" next steps on the Personal tags screen open Suggestions.
- Song details can change a No answer, by searching for the tag.
- **BREAKING**: the Teach screen and the Teach mode button are removed. Suggestions replaces them.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `tags-screen`: a tag's songs and its suggestions are listed apart; answering, keys and the next step move to Suggestions.
- `teach-screen`: every requirement is removed.
- `song-details`: tag search also finds tags answered No.
- `playback`: next and previous no longer have a rule for Teach.
- `media-keys`: the next key's teaching example is a tag's Suggestions, not Teach.
- `app-shortcuts`: the answer keys to protect are those in Suggestions, not on Teach.

## Impact

- `curria-gui/`: the tag screen, sidebar count, next-step buttons, song details search and key handling change. The Teach screen, its side list, its run state and their tests go.
- `src/`: `SuggestCandidates::one_per_song` is reused as it is. No schema change.
