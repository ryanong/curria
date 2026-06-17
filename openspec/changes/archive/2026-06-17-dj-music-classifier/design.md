## Context

`curria` is a new standalone Rust CLI application. There is no existing codebase to integrate with. The application must be self-contained: it downloads the CLAP model weights from HuggingFace Hub on first run, processes audio files locally, and stores all state in a single SQLite database file.

The primary user is a DJ with a music collection of ~10k CDJ-compatible tracks (MP3/WAV/AIFF/FLAC), some pre-labeled with a custom taxonomy (e.g., 5Rhythms: Flow, Staccato, Chaos, Lyrical, Stillness) and some unlabeled. The taxonomy is not fixed — any DJ's label system must work.

## Goals / Non-Goals

**Goals:**
- Generate semantic audio embeddings using CLAP via `candle` (Hugging Face Rust ML framework)
- Learn any DJ's custom multi-label taxonomy from a pre-labeled collection
- Classify unlabeled tracks using the trained classifier
- Support natural language semantic search over the full library
- Import library metadata from Rekordbox XML, Traktor NML, iTunes XML, and raw ID3 tags
- Detect duplicate tracks via three-layer strategy
- Run entirely offline after initial model download
- Support GPU acceleration (Apple Silicon Metal, CUDA) via candle backends

**Non-Goals:**
- Real-time audio playback or DJ mixing
- A graphical or web UI (CLI only for MVP)
- Playlist management or export back to DJ software
- BPM/key analysis (consumed from existing metadata, not computed)
- Training the CLAP model itself (frozen encoder, classifier head only)

## Decisions

### D1: Multi-chunk embedding strategy

Each track is processed as 4 audio chunks at 25%, 40%, 55%, and 70% of the track duration. Each chunk is 10 seconds (CLAP's native window). The 4 chunk embeddings are averaged into a single 512-d track embedding. This captures the body of the track while skipping intros/outros, and handles tracks with dynamic energy shifts.

**Rationale**: Single-chunk misses energy variation. Full-track processing is slow and CLAP wasn't trained on long contexts. Four evenly-spaced chunks balance coverage and compute cost.

### D2: Multi-label sigmoid classifier, not softmax

The classifier head is a single linear layer (512 → num_labels) followed per-label sigmoid activation, trained with binary cross-entropy loss. Labels are predicted independently — a track can score high on multiple labels simultaneously.

**Rationale**: A DJ's taxonomy is not mutually exclusive. A track in the 5Rhythms system may be "Flow leaning into Staccato." Softmax forces exactly one winner; sigmoid allows overlapping assignments.

### D3: Frozen CLAP encoder, trained classification head only

The CLAP audio encoder weights are frozen. Only the linear classifier head is trained on the labeled collection.

**Rationale**: Fine-tuning CLAP requires large amounts of data and significant compute. With ~10k tracks and potentially only hundreds of labeled examples per class, fine-tuning would overfit. A linear probe on frozen CLAP embeddings is standard practice and works well for this scale.

### D4: Metadata augmentation of embeddings

BPM, musical key (one-hot encoded), and genre (one-hot or embedding) are optionally concatenated to the CLAP embedding before the classifier head. This produces a (512 + N)-dimensional feature vector.

**Rationale**: CLAP captures semantic audio feel but is imprecise about exact BPM values. Metadata from DJ software analysis is more reliable for tempo/key. Combining both improves classifier accuracy, especially for energy-level distinctions (e.g., Stillness vs. Flow have very different BPM profiles).

### D5: SQLite as the sole persistence layer

All embeddings, metadata, labels, and model weights (serialized) are stored in a single SQLite database file (`~/.curria/library.db` by default, configurable). No external services required.

**Rationale**: At 10k tracks, embeddings total ~20MB. SQLite handles this trivially. Cosine similarity search over 10k 512-d vectors in Rust takes < 10ms loaded in memory. A vector DB (e.g., sqlite-vec, qdrant) would be overkill and adds operational complexity.

### D6: Unified library import with normalized schema

All four library formats (Rekordbox XML, Traktor NML, iTunes XML, raw ID3) are parsed by format-specific modules that produce a common `TrackMetadata` struct. The CLI `import` command accepts a `--source` flag. Raw ID3 scan is the fallback for any directory.

```
TrackMetadata {
    path, title, artist, album, genre,
    bpm, key, rating, custom_tags,
    duration_secs, color_label, play_count
}
```

### D7: Three-layer deduplication

1. **File hash** (SHA256): Exact byte-for-byte duplicates. Instant.
2. **Metadata fingerprint** (normalized artist + title): Same song, different encoding/format. Fast.
3. **Embedding similarity** (cosine > 0.97): Same audio, different edits or re-encodes. Batch operation. User confirms before any deletion.

Dedup is always non-destructive by default — it presents findings and requires explicit confirmation.

### D8: Crate selection

| Purpose | Crate |
|---|---|
| CLI argument parsing | `clap` (the crate, not the model) |
| ML / CLAP model | `candle-core`, `candle-transformers`, `candle-nn` |
| HuggingFace model download | `hf-hub` |
| Audio decoding | `symphonia` |
| SQLite | `rusqlite` |
| ID3 tag reading | `id3` |
| XML parsing (Rekordbox, Traktor, iTunes) | `quick-xml` |
| Serialization | `serde`, `serde_json` |
| Progress bars | `indicatif` |
| Error handling | `anyhow`, `thiserror` |

## Risks / Trade-offs

- **Embedding generation is slow on CPU**: First-time ingest of 10k tracks takes 6-14 hours on CPU. Documented clearly; users should run on Metal/CUDA or overnight. Ingest is resumable (skips already-embedded tracks).
- **Minimum labeled examples per class**: The linear classifier may underfit with fewer than ~20 examples per label. The `train` command will warn if any label has < 20 examples.
- **CLAP zero-shot quality for esoteric taxonomies**: Semantic labels like "Flow" and "Stillness" (5Rhythms) have meaning in natural language and CLAP may handle them well zero-shot. Idiosyncratic personal labels (e.g., "my 3am vibe") will need more labeled examples. Zero-shot is offered as a baseline before training.
- **symphonia AAC/M4A support**: Symphonia's AAC support requires the `symphonia-codec-aac` feature and is limited. M4A files will attempt decode but may fail gracefully with a warning, directing users to convert to FLAC/WAV.
- **Library format versioning**: Rekordbox and Traktor change their XML schemas across versions. Parsing uses tolerant deserialization (missing fields become `None`) with explicit version detection where possible.
