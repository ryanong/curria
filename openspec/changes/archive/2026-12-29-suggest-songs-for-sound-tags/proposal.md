# Proposal

## Why

A personal tag suggests songs to answer; a sound tag does not. Songs that just miss a sound tag's threshold can only be added one at a time from each song's own details, so the user has to know which they are.

Answering by key is also hard to correct. An answer moves on to the next song, so Z, which clears the selected song, does nothing right after a slip. No key skips a song, and the keys are easy to miss or not shown.

## What Changes

- A saved sound tag's page gains two tabs, Songs and Suggestions, like a personal tag's.
- Suggestions lists up to 20 songs that just miss the sound tag, most alike first, answered Yes or No in the list or with keys.
- Yes switches the sound tag on for the song. No switches it off, so the song is not suggested for it again.
- Songs still lists songs switched off that would otherwise have the sound tag. It does not list near misses answered No.

In the Suggestions of both kinds of tag:
- S skips a song: it stays unanswered, and the next one plays.
- Z and an Undo button take back the latest answer and return to its song, one step at a time. Z no longer clears the selected song.
- Backspace clears the selected song's answer.
- The keys are shown above the songs, and on the selected song's answer buttons.

Answers to a sound tag affect only the song answered. Sound tags stay untrained and their thresholds stay fixed.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `sounds-screen`: a saved sound tag's page has Songs and Suggestions, and suggests songs that just miss it.
- `tags-screen`: suggestions can be skipped, answers undone and cleared, and the keys are shown.

## Impact

- `curria-gui`: `state/tag_tabs.rs`, `state/suggestion_list.rs`, `state/sounds.rs`, `ui/tag_songs.rs`, `ui/answer_buttons.rs`, `state/answer_key.rs`, `ui/new_songs_screen.rs` (its key marks are shared) and the query worker.
- Library: `src/sound_tags/` lists the songs that just miss a term, and can clear a switch. No change to the schema.
- Follows `keep-playback-keys-after-a-click`, so that Return and the arrow keys work between answers.
