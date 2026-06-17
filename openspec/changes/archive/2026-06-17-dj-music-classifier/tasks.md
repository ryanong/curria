## 1. Project Scaffolding

- [x] 1.1 Add all dependencies to `Cargo.toml`: `clap`, `candle-core`, `candle-transformers`, `candle-nn`, `hf-hub`, `symphonia` (with mp3/wav/aiff/flac features), `rusqlite`, `id3`, `quick-xml`, `serde`, `serde_json`, `indicatif`, `anyhow`, `thiserror`, `sha2`
- [x] 1.2 Configure candle feature flags for Metal and CUDA backends behind `metal` and `cuda` cargo features
- [x] 1.3 Set up module structure: `audio`, `embeddings`, `store`, `classifier`, `search`, `dedup`, `import`, `commands`
- [x] 1.4 Define the top-level CLI structure using `clap` derive macros: subcommands `import`, `ingest`, `train`, `classify`, `search`, `list`, `dedup`

## 2. Database Layer

- [x] 2.1 Define SQLite schema: `tracks` table (id, path, title, artist, album, genre, bpm, key, rating, custom_tags JSON, color_label, play_count, duration_secs, file_hash, created_at, updated_at)
- [x] 2.2 Define `embeddings` table (track_id FK, embedding BLOB, chunk_count, created_at)
- [x] 2.3 Define `labels` table (track_id FK, label TEXT, source ENUM(manual/predicted), confidence REAL, created_at)
- [x] 2.4 Define `models` table (id, label_map JSON, weights BLOB, trained_at)
- [x] 2.5 Implement `Store` struct with `rusqlite` connection and schema migrations via `rusqlite_migration` or manual versioned DDL
- [x] 2.6 Implement upsert methods: `upsert_track`, `upsert_embedding`, `upsert_label`, `save_model`
- [x] 2.7 Implement query methods: `get_tracks_without_embeddings`, `get_labeled_tracks`, `get_unlabeled_tracks`, `load_all_embeddings`, `get_latest_model`

## 3. Library Import

- [x] 3.1 Define `TrackMetadata` struct with all normalized fields (path required, all others `Option<T>`)
- [x] 3.2 Implement Rekordbox XML parser using `quick-xml`: parse `<TRACK>` elements, extract all available fields, tolerate missing attributes
- [x] 3.3 Implement Traktor NML parser using `quick-xml`: parse `<ENTRY>` elements with `<LOCATION>` and `<INFO>` children
- [x] 3.4 Implement iTunes XML parser using `quick-xml`: parse plist dict format, map iTunes field names to `TrackMetadata`
- [x] 3.5 Implement raw ID3 scanner using `id3` crate: recursively walk directory, read tags from each audio file
- [x] 3.6 Implement `commands/import.rs`: dispatch to correct parser based on CLI flag, upsert all tracks into database, print import summary
- [x] 3.7 Implement richer-source-wins merge logic when a track exists from multiple import sources

## 4. Audio Ingestion & Embedding Pipeline

- [x] 4.1 Implement audio loader in `audio.rs`: open file with `symphonia`, decode to PCM f32 samples, resample to 48kHz mono using linear interpolation or `rubato` crate
- [x] 4.2 Implement multi-chunk extractor: given total duration, extract 10-second chunks at 25%, 40%, 55%, 70% positions; handle short tracks gracefully with warning
- [x] 4.3 Implement mel spectrogram computation matching CLAP's expected input (128 mel bins, 64ms hop, 25ms window at 48kHz)
- [x] 4.4 Download CLAP model weights from HuggingFace Hub (`laion/clap-htsat-unfused`) on first run using `hf-hub`; cache locally
- [x] 4.5 Implement `ClapAudioEncoder` wrapper in `embeddings.rs`: load model with candle, run forward pass on mel spectrogram chunk, return 512-d embedding tensor
- [x] 4.6 Implement device detection in `embeddings.rs`: prefer Metal on Apple Silicon, CUDA if available, fall back to CPU; log selected device at startup
- [x] 4.7 Implement SHA256 file hash computation for dedup (computed during ingest, stored in `tracks.file_hash`)
- [x] 4.8 Implement `commands/ingest.rs`: iterate audio files, skip already-embedded (check DB), compute 4-chunk average embedding, store in DB, display `indicatif` progress bar with ETA

## 5. Taxonomy Training

- [x] 5.1 Implement label discovery in `commands/train.rs`: scan subdirectory names for folder-based labels OR parse CSV sidecar via `--labels` flag
- [x] 5.2 Implement metadata feature extraction: normalize BPM to [0,1], one-hot encode musical key (12 semitones × 2 modes = 24 dims), concatenate to 512-d CLAP embedding → (512+25)-d feature vector
- [x] 5.3 Implement `MultiLabelClassifier` in `classifier.rs`: linear layer (feature_dim → num_labels), sigmoid activation, binary cross-entropy loss, SGD or Adam optimizer via candle-nn
- [x] 5.4 Implement training loop: load labeled embeddings + metadata from DB, create feature vectors, run N epochs, report per-label accuracy and overall loss
- [x] 5.5 Implement minimum-examples warning: print warning for any label with < 20 training examples before training begins
- [x] 5.6 Implement zero-shot baseline via `--zero-shot-baseline` flag: encode each label name as text using CLAP text encoder, compute cosine similarity per track, report per-label zero-shot accuracy
- [x] 5.7 Serialize trained model weights and label map to JSON/bytes, save to `models` table in DB with timestamp
- [x] 5.8 Print training summary: per-label precision/recall, overall accuracy, number of examples per label

## 6. Track Classification

- [x] 6.1 Implement `commands/classify.rs`: load latest model from DB, load all unclassified track embeddings, compute feature vectors
- [x] 6.2 Apply classifier: run linear forward pass + sigmoid, apply threshold (default 0.5, configurable via `--threshold`), assign labels that exceed threshold
- [x] 6.3 Store predicted labels and raw confidence scores in `labels` table with `source=predicted`
- [x] 6.4 Implement `--all` flag to re-classify all tracks including those with existing predictions
- [x] 6.5 Print classification summary table: label name → count of tracks assigned

## 7. Semantic Search

- [x] 7.1 Implement `ClapTextEncoder` in `embeddings.rs`: tokenize query text, run CLAP text encoder forward pass, return 512-d embedding
- [x] 7.2 Implement `commands/search.rs`: encode query text, load all audio embeddings into memory, compute cosine similarity for each track, rank and return top-N
- [x] 7.3 Apply optional filters before ranking: `--label` (filter by label), `--bpm-min/max` (filter by BPM range), `--key` (filter by key), `--genre`
- [x] 7.4 Format and print results as a table: rank, title, artist, BPM, key, labels, similarity score
- [x] 7.5 Implement `--limit` flag (default 10) for result count control

## 8. Deduplication

- [x] 8.1 Implement Layer 1 dedup in `dedup.rs`: group tracks by `file_hash`, report exact duplicate groups
- [x] 8.2 Implement Layer 2 dedup: normalize artist + title strings (lowercase, strip punctuation), group matching pairs as metadata duplicates
- [x] 8.3 Implement Layer 3 dedup: load all embeddings into memory, compute pairwise cosine similarity, collect pairs above `--similarity-threshold` (default 0.97) as near-duplicates
- [x] 8.4 Implement `commands/dedup.rs`: run all three layers, merge results, print structured report with detection method per group
- [x] 8.5 Implement interactive confirmation flow for `--confirm` flag: show each duplicate group, prompt user to select which copy to keep, remove others from DB (not from disk)

## 9. Browse / List Command

- [x] 9.1 Implement `commands/list.rs`: query tracks from DB with optional `--label` filter
- [x] 9.2 Display results as a paginated table: title, artist, BPM, key, labels with confidence scores
- [x] 9.3 Support `--sort` flag: sort by title, artist, bpm, or similarity (when combined with a query)

## 10. Integration & Polish

- [x] 10.1 Write integration test: ingest a small set of test audio files, verify embeddings are stored correctly
- [x] 10.2 Write integration test: train classifier on synthetic labeled data, verify predictions are generated
- [x] 10.3 Write integration test: run semantic search, verify results are ranked by cosine similarity
- [x] 10.4 Write integration test: run dedup on a known duplicate pair, verify detection
- [x] 10.5 Add `--db` global flag to specify custom database path (default: `~/.curria/library.db`)
- [x] 10.6 Add first-run model download flow with clear user messaging ("Downloading CLAP model weights (~1.2GB)...")
- [x] 10.7 Ensure all error messages are actionable (tell the user what to do next, not just what failed)
- [x] 10.8 Test on MP3, WAV, AIFF, and FLAC sample files; verify AAC fails gracefully with warning
