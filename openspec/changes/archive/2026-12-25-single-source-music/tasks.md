# Tasks

## 1. Check before building

- [x] 1.1 Embed a song and its 64 kbps AAC re-encode with curria's CLAP encoder and verify their likeness is at least 0.99; if not, record it and revisit the CLAP threshold with the user before group 4
- [x] 1.2 Archive `add-watched-folders-and-match-sources` and verify `openspec validate single-source-music` passes against the synced specs

## 2. Fingerprint

- [x] 2.1 Add `rusty-chromaprint`, take a fingerprint in the analysis pass from the samples it already decodes, and verify with tests that a re-encoded fixture matches and a different fixture does not
- [x] 2.2 Add the migration storing the compressed fingerprint with its version, register it, run `UPDATE_SCHEMA=1 cargo test --lib schema_file`, bump the analysis version, and verify tests pass

## 3. One source

- [x] 3.1 Remove watched folders from sync, the library and Sources, and verify that folder songs are hidden on the next sync with their tags kept
- [x] 3.2 Keep hidden songs out of lists, training, search, writes, analysis and listening, and verify with tests for each

## 4. Matching

- [x] 4.1 Implement the same-song test (fingerprint, length within 2 s, CLAP at least 0.99) and verify with tests for a re-encode, an instrumental and an edit
- [x] 4.2 Pair copies one to one, by file name then in any order, and verify with tests for two-and-two and one-and-two
- [x] 4.3 Run matching after new tracks are analyzed and listened to: move the home id to the hidden track and delete the new row, and verify that tags, set places and sound tags survive
- [x] 4.4 Report unclear pairs in the sync report and on Sources, and verify with a test and a `sources` screenshot

## 5. Cleanup

- [x] 5.1 Start a background job at launch that deletes hidden tracks' results below the current versions, and verify with tests that current results, tags and sets are kept

## 6. Integration

- [x] 6.1 On a copy of `~/.curria/library.db`, sync with folders removed, then simulate importing three folder songs into Music, and verify they come back with their tags
- [x] 6.2 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor` and verify both pass
