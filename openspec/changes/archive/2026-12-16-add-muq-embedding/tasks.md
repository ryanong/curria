## 1. Model file

- [x] 1.1 Turn `export_muq_prototype.py` into `scripts/export_muq.py` with pinned dependencies, writing to `~/.curria/models/`; verify that running it from a clean environment produces a file and prints a maximum difference from the PyTorch model below 1e-4
- [x] 1.2 Add a models directory to `src/infra/paths.rs` and a typed error for a missing model file; verify with a test that the message names the path and the script

## 2. Encoder

- [x] 2.1 Add `MuqEncoder` in `src/embedding`, taking 48 kHz windows, resampling them to 24 kHz and returning one unit-length 1024-d track vector; verify shape, unit length and wrong-length input with unit tests
- [x] 2.2 Compile `ort/coreml` in on macOS only, run MuQ through it one window at a time, and fall back to the CPU with a note; verify the existing `coreml` feature still controls CLAP alone and that a non-macOS target still resolves
- [x] 2.3 Measure CPU against CoreML from Rust on at least 20 tracks and record the numbers beside the setting; enable CoreML by default only if it is faster and cosine similarity to the CPU is at least 0.9999
- [x] 2.4 Run the encoder twice and confirm disk use in the system temp folder and `~/.curria/coreml-cache` does not grow on the second run; record the cache size
- [x] 2.5 Compare Rust embeddings with the PyTorch model on 20 real tracks, using identical windows; verify cosine similarity is at least 0.999 for each

## 3. Storage

- [x] 3.1 Add the `muq_track_embeddings` migration; verify it is idempotent and that opening an existing database leaves its CLAP rows unchanged
- [x] 3.2 Add `MUQ_VERSION` and extend the increment rule in `src/embedding/mod.rs`; verify `embedding::VERSION` is unchanged
- [x] 3.3 Add repository methods to write and read MuQ embeddings and to list tracks missing one; verify with tests for missing, stale and current rows

## 4. Ingest

- [x] 4.1 Make the ingest plan record which embeddings each track needs, and report the MuQ top-up cost; verify with tests for a new track, a CLAP-only track, a complete track and `--reprocess`
- [x] 4.2 Decode once, compute only what is missing and commit it in one transaction; verify that topping up a CLAP-only track leaves its CLAP rows byte-identical
- [x] 4.3 Share one MuQ session between workers behind a mutex, loaded only when the plan needs it; verify `--jobs 1` and `--jobs 4` agree within the specified tolerance
- [x] 4.4 Fail before processing when the model file is missing, and update the `--jobs` memory note with a measured figure; verify with an integration test and `curria ingest --help`

## 5. Check the gain before wiring it in

- [x] 5.1 Ingest a **copy** of the real library and confirm every present track has a MuQ embedding; record the time taken
- [x] 5.2 Extend `examples/feature_integration.rs` to compare CLAP + tempo with CLAP + MuQ + tempo over 31 paired splits, reporting recall and precision for every label; record the results in `design.md`
- [x] 5.3 **Stop and review with the user** unless LYRICAL recall improves by at least 5 points and no other label loses more than 2 points

## 6. Train and classify

- [x] 6.1 Carry both embeddings in `EvalSample` and build the vector as CLAP ++ MuQ ++ computed features; verify with a test of the layout, and that separability still reads only CLAP
- [x] 6.2 Change the layout descriptor to name both embeddings and the MuQ version, and replace the uses of `EMBEDDING_DIM` that mean "width of the embedding block"; verify with descriptor and weight round-trip tests
- [x] 6.3 Check version and layout before decoding weights, refusing models with no layout; verify that a stored CLAP-only model gives the "run `curria train`" error and not a weight-size error
- [x] 6.4 Handle tracks missing either embedding in train and classify as the specs describe, resolving today's difference between the spec (training aborts) and the code (training skips them); verify with integration tests
- [x] 6.5 Report CLAP and MuQ contributions separately in `classify --explain`; verify the parts and the bias add up to the label's logit

## 7. Finish

- [x] 7.1 Update the affected `examples/` and `curria-gui`; verify with `cargo check --workspace --all-targets` and the GUI tests
- [x] 7.2 Add tests that search, dedup and candidate suggestions return the same results with and without MuQ embeddings
- [x] 7.3 On the library copy, run ingest, train and `classify --all`; record per-label readiness before and after, including whether LYRICAL is still gated, and whether STACATO's calibrated cut-off recovers the precision it lost at 0.5 (see "To revisit: label cut-offs" in `design.md`)
- [x] 7.4 Remove `export_muq_prototype.py` from this change folder once `scripts/export_muq.py` replaces it, and run the full test suite
