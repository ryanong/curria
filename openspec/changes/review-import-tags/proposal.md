# Proposal

## Why

DJs already describe their songs in the genre field and in crate playlists, but curria ignores both: tags start empty and genre is only a search filter. Reusing what the DJ already wrote gives confirmed labels from the first import, and writing tags back into genre keeps the DJ's library in step with curria on any system.

## What Changes

- After a sync, the user reviews genre tokens that are not yet tags: each becomes a tag or is ignored. Ignored tokens are not asked again and can be un-ignored on the Tags screen.
- After a sync, the user reviews new playlists as tag, journey or ignore, with a pre-filled guess.
- Genre tokens and playlists turned into tags give their songs confirmed labels. Names match ignoring capitals and surrounding spaces, so a genre token and a playlist with the same name become one tag.
- Every tag change writes straight to the genre tag of the song's audio files, separated by `;`, using the tag's name in curria. Tokens curria does not own are left untouched.
- Genre is read from the audio file on sync, even for a Rekordbox home, so the file is the source of truth for genre.
- **BREAKING**: curria now writes to audio files' genre tags. Until now, its only writes to the home were playlist writes.

## Capabilities

### New Capabilities
- `genre-tags`: splitting the genre field into tokens, matching them to tags, the ignored list, and writing tags back to the genre tag of audio files.
- `import-review`: reviewing new genre tokens and playlists after a sync and turning them into tags, journeys or ignored items.

### Modified Capabilities
- `library-sync`: curria may write the genre tag of audio files, and reads genre from the file.
- `tags-screen`: the user can see and un-ignore ignored genres.
- `journeys`: a playlist chosen as a journey on review becomes a journey.

## Impact

- `src/catalog/home/file_tags.rs` (writing genre with lofty), `src/catalog/home/rekordbox.rs` (genre now comes from the file), `src/catalog/repository.rs`, migrations (ignored genres, playlist review choices).
- Label storage and history, so that tag changes trigger genre writes and undo reverses them.
- GUI: a review flow after sync, an ignored-genres section on the Tags screen, progress for background writes.
- iTunes/Apple Music import is out of scope (later).

## Design reference

"Curria unified" canvas: https://claude.ai/artifact/4gJNrJaLb1HVufBiUSB1vE, boards: Import 1 (`ImportPlaylists`), Import 2 (`ImportGenres`), Import 3 (`ImportSounds`).
