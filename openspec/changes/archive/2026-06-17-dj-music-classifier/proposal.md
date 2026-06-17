## Why

DJs managing large music collections have no good tool for semantically classifying and searching tracks by audio feel, energy, and custom taxonomies. Existing DJ software relies on manual tagging and genre metadata — it cannot learn a DJ's personal classification system or answer natural language queries like "find me something flowing and ethereal with no vocals."

## What Changes

- **New CLI application** `curria` written in Rust
- **Audio embedding pipeline** using CLAP (Contrastive Language-Audio Pretraining) via the `candle` ML framework to generate semantic audio embeddings
- **Multi-label classifier** that learns any DJ's custom taxonomy from a pre-labeled music collection
- **Semantic search** over the full library using natural language queries
- **Multi-library import** supporting Rekordbox XML, Traktor NML, iTunes XML, and raw ID3 tags
- **Deduplication** via file hash, metadata fingerprint, and embedding-based similarity
- **SQLite-backed store** persisting embeddings, metadata, and labels

## Capabilities

### New Capabilities

- `audio-ingestion`: Load and process audio files, compute multi-chunk CLAP embeddings, store in SQLite
- `library-import`: Parse DJ library formats (Rekordbox, Traktor, iTunes, ID3) into a normalized metadata schema
- `taxonomy-training`: Train a multi-label sigmoid classifier on pre-labeled tracks to learn any DJ's custom label taxonomy
- `track-classification`: Apply the trained classifier to unlabeled tracks and write predicted labels back to the store
- `semantic-search`: Natural language search over the library using CLAP text encoder cosine similarity against stored audio embeddings
- `deduplication`: Detect and surface duplicate tracks via three-layer strategy (file hash, metadata match, embedding similarity)

### Modified Capabilities

None — this is a new application.

## Risks & Unknowns

- **Embedding generation time**: CLAP forward passes on CPU are slow (~2-5s/track). On Apple Silicon Metal or CUDA this is ~0.3-0.5s/track. For 10k tracks the one-time ingest cost is significant on CPU. Must support GPU acceleration via candle's Metal/CUDA backends.
- **CLAP model availability**: The CLAP model weights must be downloadable from HuggingFace Hub at first run. Requires network access on initial setup.
- **Multi-label training data volume**: If a DJ has very few labeled examples per class (< 20), the linear classifier may underfit. May need to document a minimum threshold.
- **Audio format coverage**: CDJ-compatible formats (MP3, WAV, AIFF, FLAC) must all be supported via `symphonia`. AAC/M4A coverage in symphonia is limited and may require a feature flag or fallback.
- **Rekordbox/Traktor XML schema versioning**: Library export formats differ across software versions. Parsing must be tolerant of missing fields.
