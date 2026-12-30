# Tasks

## 1. Decide whether it works in the app

- [x] 1.1 Write `scripts/export_muq_mulan.py`: `log_mel.onnx`, `encoder.onnx` (matching and tagging outputs) and `text.onnx` from the pinned revision. Verify that both audio outputs and the text output agree with PyTorch to a cosine of at least 0.9999 on real 10-second windows and on searches
- [x] 1.2 Trim the text half's word list and tokenizer to Latin script in the export. Verify that a list of searches, artist names and accented words is split alike and gives equal vectors; if any differs, ship the full list and record why in design.md
- [x] 1.3 Run the exported audio half in Rust through an example, on CoreML and on the CPU. Verify that the two agree to at least 0.9999, and record in design.md the time per window beside CLAP and MuQ on the same 20 songs, the memory of each half, and the file sizes
- [x] 1.4 Show the user the speed, memory and download size, and stop unless they choose to go on. If ONNX is too slow or disagrees, try Candle against the same checks first. Verify that the decision is recorded in design.md

## 2. The model in the library

- [x] 2.1 Host the files with a model card giving the authors, the CC BY-NC 4.0 licence and what was changed, after the user agrees to publish them. Verify that every file downloads and passes its SHA-256 with `cargo test --lib every_model_file_downloads -- --ignored`
- [x] 2.2 Add the audio encoder, giving both vectors for each window from one pass, falling back to the CPU with a note. Verify with tests of widths, unit length, and agreement with vectors saved from PyTorch
- [x] 2.3 Add the text encoder, loaded apart from the audio half, with the tokenizer's features enabled. Verify with tests against saved vectors, and that a query it cannot read is reported as such
- [x] 2.4 Once the new files are up and verified, delete the Hugging Face repository `ryanong7/curria-muq-large-l4-8-v1`, as the user asked. The current app need not keep working. Verify that the repository is gone

## 3. Listening and storage

- [x] 3.1 Add the migration that recreates the vector tables, empty, with a `tagging` column, empties the recorded sound terms and members, and drops `muq_track_embeddings`; regenerate `schema.sql`. Verify with the schema test
- [x] 3.2 Resample windows to 24 kHz with pinned settings. Verify with a test that a tone above 12 kHz leaves no alias
- [x] 3.3 Have ingest store both vectors for each window and song in one transaction, under version 5, and remove `MUQ_VERSION`. Verify with tests of a new song, an interrupted run, and one worker against four
- [x] 3.4 Take `muq_track_embeddings` out of the cleaning of missing songs' results. Verify that its tests pass

## 4. What reads the vectors

- [x] 4.1 Encode searches with the text half, in the library and the GUI's search worker, and say when words cannot be searched by sound. Verify with tests of a Latin and a non-Latin query, and a screenshot of the message at 960×600
- [x] 4.2 Feed the classifier the matching and tagging vectors, change the layout descriptor, and use the new text half for the zero-shot baseline. Verify with tests that a model with another layout is still refused

## 5. Tuning on the user's library

- [x] 5.1 On a copy of the library, listen to every song with the app's own code. Record the time taken, and verify that no song failed
- [x] 5.2 Repeat the tagging and similar-song comparison of design.md on those vectors. Verify that LYRICAL's gain holds and that no tag drops by more than 1 point; if not, show the user before going on
- [x] 5.3 Suggest a threshold for each of the 29 sound terms, with songs on both sides of it, and set each after the user has listened. Verify that every term in `vocabulary.toml` has a threshold the user confirmed
- [x] 5.4 Measure again the same-song likeness on known copies and on different versions, the separability floor, and the tempo check against file BPMs. Record each in design.md, and verify that tempo agreement is no lower than with CLAP
- [x] 5.5 Compare one average per song with averages kept apart for middle and edges, and for calm and intense parts, on the same splits. Record the results in design.md. Adopting one is a change of its own, and only if LYRICAL clearly gains and no tag drops by more than 1 point

## 6. Taking CLAP and MuQ out

- [x] 6.1 Remove the CLAP and MuQ encoders, their front end, `scripts/export_muq.py` and the examples that only they used. Verify that no unused code is left and the workspace builds without warnings
- [x] 6.2 Credit MuQ-MuLan in About, the models screen and the README, with the download size. Verify with a screenshot of About, and that no mention of CLAP or plain MuQ is left outside history

## 7. Whole app

- [x] 7.1 Run `cargo test --workspace` with the default features and with `--features=rekordbox,traktor`. Verify that both pass
- [x] 7.2 In the app, on a copy of the library, run the update to the end, then search, open a sound tag and see suggestions for a set. Verify that each works, that personal tags are trained, and take screenshots at 960×600 and the default size

## Workflow follow-up

- Before the user's own library is opened with the new version, ask them to back it up in Settings: it holds their ratings and sets.
- When archiving, replace "CLAP" in the Purpose of the `sound-tags` and `semantic-search` specs.
- Ask the user whether to delete the CLAP and MuQ files left in this Mac's Hugging Face cache.
- Propose "Like this set" as its own change.
