# Tasks

## 1. Vocabulary

- [x] 1.1 Add a vetting example that scores candidate terms against a library and reports counts and top and bottom songs, and verify it runs on a fixture library
- [x] 1.2 Apply the phrase-over-word rule in the vetting example (flag terms whose scores barely separate songs), and verify that its report flags terms that score nearly every song alike, such as "tabla", on a real library
- [x] 1.3 Ship the vocabulary data file (term, group, threshold) with a loader, and verify loader tests reject duplicate terms and missing thresholds

## 2. Membership

- [x] 2.1 Compute and cache term text embeddings, and song counts per term, and verify a test where counts match songs at or above the threshold
- [x] 2.2 Store saved sound tags with membership snapshots, apply them to new songs after ingestion, and verify the saved and new-song scenarios in `tests/`
- [x] 2.3 Keep sound tags out of training, teaching and readiness, and reject name clashes with personal tags, and verify with tests

## 3. Search

- [x] 3.1 Let unwanted terms and the tag filter match saved sound tag names, using derived membership, and verify the exclude-sound-tag, search-within-sound-tag and unsaved-term-stays-a-sound scenarios in `tests/`

## 4. Genre write-back

- [x] 4.1 Include sound tags in the genre writer's tag set, and queue rewrites when membership changes or a sound tag is removed, and verify the remove scenario

## 5. Sounds screen

- [x] 5.1 Add library API calls to list or filter terms with counts, preview a term's songs, and save or remove, and verify with library API tests
- [x] 5.2 Superseded by `unified-app-shell` (sidebar lists personal and sound tags); verify nothing remains to do here once that change lands
- [x] 5.3 Build the Sounds screen (grouped starter terms, filtering without free text, preview with playback, save and remove), and label personal versus sound tags in tag lists, and verify by running the app

## 6. Integration

- [x] 6.1 End to end: save a sound tag, check the song files' genre, ingest a new matching song, remove the tag. Verify `openspec validate add-sound-tags --strict` passes

## 7. Switched by hand

- [x] 7.1 Store per-song sound tag switches and apply them after the threshold, and verify tests that a switched-off song stays off after re-analysis and a switched-on song below threshold keeps it
- [x] 7.2 Show a sound tag's songs with likeness and a switch per row, and saved terms first in Find a sound, and verify state tests and by running the app
