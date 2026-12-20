# Tasks

## 1. Genre tokens

- [x] 1.1 Add a genre token parser (split on `;` `,` `/`, trim, case-fold key, join with `; `) and verify unit tests for mixed separators, empty tokens and case
- [x] 1.2 Add the ignored-genres table and repository methods, and verify with a migration test and repository tests

## 2. Genre from files on sync

- [x] 2.1 Read genre from the audio file for every home kind, falling back to the home's value, and verify the Rekordbox stale-genre scenario in `tests/`
- [x] 2.2 On sync, give confirmed labels for tokens matching tags and skip ignored tokens, and verify with a sync integration test

## 3. Genre write-back

- [x] 3.1 Write only the genre tag with lofty via temp file and rename, and verify round-trip tests on mp3, m4a, flac, aiff and wav fixtures keep other tags and audio intact
- [x] 3.2 Rewrite genre from a song's tags (add or remove tag names, keep other tokens in order) and verify the add, remove and duplicate-copy scenarios
- [x] 3.3 Add a background genre-write queue triggered by every label change, including undo, with pending retry on sync, and verify a failed write is retried and undo restores genre
- [x] 3.4 On sync, queue differing file genres as waiting changes instead of writing them (done in `sources-update-and-approvals`: `home_genre_changes.rs`, `HomeLibrary::set_genre`), write approved ones into a Rekordbox home via `rbox` with backup and readiness, and verify the waiting, Rekordbox-closed and app-open scenarios against a fixture DB
- [x] 3.5 On sync, queue differing Traktor genres for approval and, once approved, rewrite only the `GENRE` attribute of their entries (needs `add-traktor-home`), and verify a byte-for-byte test that nothing else in the fixture collection changes
- [x] 3.6 Update the library-sync docs and the Sources screen copy so playlist approval no longer implies it is the only home write

## 4. Import review

- [x] 4.1 Add the playlist review table and the pure playlist-guess function, and verify unit tests for smart, dated, Sets folder, >45 and small playlists
- [x] 4.2 Add library API calls to list pending genre tokens (with song counts) and pending playlists, and to apply choices (tag, journey, ignore), and verify the make-tag, ignore, same-name-one-tag and playlist-as-journey scenarios in `tests/`
- [x] 4.3 Build the GUI review flow after sync in three steps (playlists, genres, sounds from `add-sound-tags`) with number keys, too-few notes, song preview and undecided-as-ignored on finish, and verify state tests for keys and finish, then by running the app against a fixture library

## 5. Tags screen

- [x] 5.1 Show ignored genres with song counts and an Un-ignore action, and verify un-ignoring offers the token for review again

## 6. Integration

- [x] 6.1 Run end to end: sync a fixture library, review genres and playlists, tag a song, undo, re-sync. Verify the file genres and labels match the specs and `openspec validate review-import-tags --strict` passes
