## Context

curria is a single Rust crate (~17k lines) with a CLI binary. Modules are organised by technique, and every command reaches directly into a single `Store`:

```
main.rs ──► commands/* ──► { import, audio, mel, embeddings, analysis/*, featurization,
                             classifier, eval, readiness, search, dedup }
                                              │
                                              ▼
                        store.rs — every table, every migration, and domain
                        types imported from import, analysis, featurization, readiness
```

Specific tangles this design resolves:

- `store.rs` depends on four domain modules; persistence should depend on nothing domain-side it does not own.
- `commands/train.rs::run` (~300 lines) and `commands/classify.rs::run` hold dataset assembly, model compatibility checks, threshold resolution, gating policy and attribution, interleaved with printing.
- The trained model has no type: weights, standardizer, thresholds, layout and analyzer version are assembled separately by `train` and reassembled by `classify`.
- `TrackRecord` (19 fields, mostly tag-derived) is passed to every module, including the classifier path its doc comment says tags must never reach.
- `write_track_embedding` updates `tracks.file_hash` from inside the embedding transaction — one context writing another's table implicitly.
- `analyzer.rs` holds two unrelated versions (`ANALYZER_VERSION` for embeddings, `FEATURE_VERSION` for features).
- `main.rs` and `lib.rs` both declare every module, compiling the crate twice and masking dead code.
- `labels.source` is a string compared in six places.

Constraints: a Rust-native GUI (Tauri or egui) will link the library directly; the modules are interdependent and will never ship separately; existing databases must open unchanged.

## Goals / Non-Goals

**Goals:**

- Domain contexts with one-way dependencies and a small public surface per context.
- A library API a GUI can drive: typed results, no terminal output, progress, cancellation, typed errors.
- Structure that admits a follow-up label approve/reject lifecycle without another restructure.
- Behaviour preserved exactly, except the candidate-selection fix.

**Non-Goals:**

- Separate crates / a Cargo workspace. The contexts are interdependent by design.
- Schema changes of any kind.
- The label approval lifecycle, approved-label weighting, or wiring the audit subset into the binary. Follow-up change.
- A warm in-memory search index, connection pooling, or other GUI-runtime performance work. Search keeps loading per query.
- A unified provenance/staleness model across embedding, feature and model versions.

## Decisions

### D1 — One crate, domain modules, `main.rs` uses the library

```
src/
  lib.rs          Library facade + re-exports of each context's public API
  catalog/        tracks, tags, labels, import/{rekordbox,traktor,itunes,scan}, dedup
  signal/         decode, resample, chunking, stft
  embedding/      clap (audio + text encoders, log-mel front end), version, similarity
  features/       frames + estimators (tempo, key, dynamics, articulation, spectral, stereo), version
  modeling/       featurization, classifier, evaluation, readiness, trained_model,
                  train_model.rs, classify_tracks.rs
  search/         filters, ranking, explain
  infra/          db (connection, unit of work), migrations, paths, config
  cli/            args, one module per command, presenters, progress bar
  lab/            research-only code used by examples (feature = "lab")
  main.rs         parses args, calls cli::run
```

Dependency direction:

```
                     cli ─────────────────────────────┐
                      │                               │
        ┌─────────────┼──────────────┬────────────┐   │
        ▼             ▼              ▼            ▼   ▼
     search ──► modeling ──► { embedding, features } ──► signal
        │           │              │
        └───────────┴──────► catalog ◄────────────────────── (AudioSource only)
                                   │
                       all ──► infra
```

`main.rs` declares no modules and depends on `curria::` only. Alternative considered: a workspace of crates (compiler-enforced boundaries). Rejected: the contexts share one database and one release, and the boundary benefit does not repay the per-crate API ceremony. Boundaries are enforced by module visibility — each context exposes a `mod.rs` facade; internals are `pub(crate)` or private.

### D2 — Catalog is the user's truth; embedding, features and modeling are derived

`catalog` absorbs `import`, `dedup`, track storage and label storage. It is where curation features (approve/reject, crates, notes) will grow, so it is a full context rather than a read-only view. `embedding` and `features` hold versioned facts derived from audio; `modeling` holds inferred facts. Derived contexts never modify catalog data except through catalog's API.

### D3 — `AudioSource` and `TrackTags` replace `TrackRecord` at boundaries

```
AudioSource { id: TrackId, path, duration_secs }      → embedding, features, modeling
TrackTags   { title, artist, album, genre, bpm, key,   → catalog, search, cli
              rating, color, play_count, … }
Track       { source: AudioSource, tags: TrackTags, file_hash }   (catalog-internal and read side)
```

`TrackId` is a newtype over `i64`. Modeling's training example is built from `AudioSource` + embedding + computed features, so tag data is unreachable from the classifier path by type. Alternative: keep one struct and rely on review. Rejected — the rule has already been stated in a comment and that is exactly what is being replaced.

### D4 — Per-context repositories over a shared connection, with a unit of work

Each context owns a repository for its tables:

| Context | Tables |
|---|---|
| catalog | `tracks`, `labels` |
| embedding | `embeddings`, `track_embeddings` |
| features | `audio_features` |
| modeling | `models`, `label_readiness` |
| lab | `tempo_reference`, `holdout`, `audit_subset` |

Repositories borrow a `&Connection` (reads) or `&Transaction` (writes). A write spanning contexts opens one transaction in the use case and passes it to each repository — ingest calls `embedding_repo.write(&tx, …)` and `catalog.record_file_hash(&tx, …)` in one commit, replacing the hidden `UPDATE tracks` inside `write_track_embedding`.

**Work-queue joins are the one sanctioned cross-context read.** `tracks needing embeddings` and `tracks needing features` join their own table against `tracks(id, path, duration_secs)` and return `AudioSource`. These three columns are catalog's published read view; no other catalog column may be read outside catalog. Alternative: fetch all ids from catalog and diff in memory. Rejected — two queries and a set difference for no boundary gain.

**Track deletion cascades in the database.** `ON DELETE CASCADE` already removes a track's rows from every context; `catalog.remove_track` does not call other contexts.

### D5 — Migrations stay central

`infra/migrations.rs` holds one ordered list of idempotent steps, each tagged with its owning context, executed in foreign-key order (`tracks` first). The existing `CREATE TABLE IF NOT EXISTS` / `add_column_if_missing` steps move verbatim, so existing databases see no change. Alternative: per-context `migrate()` functions. Rejected by the user — one list is easier to reason about for ordering and history, and the contexts never ship separately.

### D6 — Catalog owns labels and every label write

One `labels` table (kept — a single table makes a future "approve this prediction" a state change on one row family rather than a cross-table move). `source` becomes an enum at the Rust boundary:

```rust
enum LabelSource { Manual, Predicted { confidence: f64, provisional: bool } }
```

stored as the existing `source` / `confidence` / `provisional` columns. All label writes go through catalog methods named for the domain act — `assign_manual(track, label)`, `propose_prediction(track, label, confidence, provisional)`, `clear_predictions(track)`. Modeling never writes label rows directly. Catalog also answers the two questions modeling asks: the manually labeled training set (as `AudioSource` + labels) and the tracks eligible for classification.

**Follow-up seam:** the approve/reject lifecycle adds variants to `LabelSource` and methods to catalog; training-set assembly already lives in exactly one place (catalog → modeling handoff) where per-label weights can later be attached. Nothing else needs to move.

### D7 — `TrainedModel` aggregate

```rust
struct TrainedModel {
    id, label_names, classifier weights, standardizer,
    thresholds: Option<Vec<f64>>, feature_layout: Option<String>, analyzer_version: Option<i64>,
}
impl TrainedModel {
    fn ensure_compatible(&self) -> Result<(), ModelError>;   // analyzer version + layout
    fn threshold_for(&self, label: usize, override_: Option<f64>) -> f64;
    fn predict(&self, example: &FeatureVector) -> Vec<f32>;
}
```

The modeling repository persists and loads it whole. The compatibility checks move from `classify.rs` into `ensure_compatible`, so any client gets them.

### D8 — Use cases return reports; the CLI presents them

Each command becomes a use-case service named as a verb — `ImportLibrary`, `IngestTracks`, `AnalyzeTracks`, `TrainModel`, `ClassifyTracks`, `AssessReadiness`, `SuggestCandidates`, `SearchLibrary`, `FindDuplicates`, `ListTracks` — returning a report type (`TrainOutcome`, `ClassifyReport`, …). All `println!`/`eprintln!` move to `cli/presenters`, including `EvalReport::print`. The CLI's output is kept byte-identical where practical; the integration tests are the guard.

### D9 — Progress and cancellation via a trait

```rust
pub trait Progress: Sync {
    fn start(&self, total_weight: u64);
    fn advance(&self, weight: u64);
    fn warn(&self, message: &str);
    fn is_cancelled(&self) -> bool;
}
```

`cli/progress.rs` implements it with `indicatif`; tests and non-interactive callers use a no-op. The existing single-writer pattern in ingest and analyze stays: workers check `is_cancelled` before taking the next track, and the writer commits per track, so cancellation never leaves a partial track.

### D10 — Typed errors per context, `anyhow` at the edge

Each context defines a `thiserror` enum for failures a client can act on (`ModelError::NotFound`, `ModelError::IncompatibleAnalyzer { stored, current }`, `ModelError::IncompatibleLayout { stored, current }`, `TrainingError::NoLabeledTracks`, …). Unexpected failures (I/O, SQLite, decode) are wrapped, not enumerated. The CLI converts to `anyhow` and keeps today's messages.

### D11 — Versions live with what they version

`ANALYZER_VERSION` moves to `embedding::VERSION`, `FEATURE_VERSION` to `features::VERSION`, each with its existing increment-rule doc. Naming stays distinct in the stored columns (unchanged).

### D12 — `Library` facade

```rust
pub struct Library { db: Db, config: Config }
impl Library {
    pub fn open(paths: &Paths, config: Config) -> Result<Self, OpenError>;
    pub fn catalog(&self) -> Catalog<'_>;
    // use-case entry points delegate to the services in D8
}
```

Holds a single `rusqlite::Connection` (`Send`, not `Sync`). Concurrency beyond today's single-writer pattern is a GUI-runtime concern, deferred.

### D13 — Research code behind a `lab` feature

`traktor.rs` beatgrid reading, `tempo_reference`/`holdout`/`audit_subset` access, and evaluation variants used only by `examples/` move to `lab/` under `#[cfg(feature = "lab")]`; each example declares `required-features = ["lab"]`. Code reachable from neither the binary nor any example is deleted. Alternative: keep everything `pub`. Rejected — it keeps the public surface meaningless and the dead-code warnings silent.

### D14 — Classification and suggestion targets

`get_unlabeled_tracks` returned tracks without *predicted* labels. As a result, classify re-predicted labels the user had already assigned, and suggestion offered tracks already hand-labeled with the requested label while hiding every track the model had an opinion on. Tracks are multi-label, so every rule below is per label, not per track. It is replaced by one rule per use case:

| Use case | Tracks | Labels stored |
|---|---|---|
| default `ClassifyTracks` | every track with an embedding | only labels the track carries neither manually nor as a prediction |
| `ClassifyTracks --all` | every track with an embedding | predictions cleared first, then every label the track does not carry manually |
| `SuggestCandidates` for label L | tracks without a manual L (`tracks_without_manual_label(L)`); other manual labels and any predictions irrelevant | — |

The "never predict a label the track already has" rule lives in catalog's `propose_prediction`, which declines a label already on the track, rather than in classify. Any future caller gets it for free, and it is the same place the follow-up approve/reject lifecycle will enforce "never re-propose a rejected label". Classify runs the model over every track on each run; the linear head makes that negligible next to loading embeddings.

Done first, before the restructure, as an isolated behaviour change with its own tests, so the restructure itself stays behaviour-preserving.

## Risks / Trade-offs

- [Large mechanical diff obscures history] → Move files with `git mv` in commits that contain moves only; behaviour changes land in separate commits.
- [Silent behaviour regression during extraction] → The integration suite must pass unchanged in assertions at every task group; CLI output of `train`, `classify` and `readiness` is diffed against a pre-change capture on a real library before archive.
- [Examples rot behind the feature flag] → CI-equivalent check: `cargo check --examples --features lab` is part of each task group's verification.
- [Byte-identical CLI output not always practical once printing moves] → Allowed to differ only in whitespace; any wording change is called out in the task that makes it.
- [`AudioSource` split churns every signature] → Introduce the types first alongside `TrackRecord`, migrate call sites context by context, delete `TrackRecord` last.
- [`classify` now runs on manually labeled tracks and can predict extra labels for them] → Intentional per the modified `track-classification` spec: those extra predictions are suggestions for multi-label tracks, and never duplicate a label the track already carries.

## Migration Plan

No data migration. Each task group lands as its own commit (or PR), compiles, and passes the full test suite. Rollback is reverting the last group.

## Open Questions

- Should `list`'s label filter and `search`'s joined rows become a catalog read model (SQL view) now, or wait for the GUI's library grid to define its shape? Default: wait; they move into catalog/search as-is.
- Does `readiness`'s candidate ranking belong in modeling (it is similarity computation) or catalog (it is a curation workflow)? Default for this change: the ranking function lives in modeling, the use case that feeds it catalog's candidates lives alongside it.
