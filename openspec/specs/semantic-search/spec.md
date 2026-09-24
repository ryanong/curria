# semantic-search Specification

## Purpose

Define how a natural-language query is matched against stored CLAP embeddings:
the two ranking modes (track-level mean and per-section), the filters and result
presentation offered, and the in-memory latency budget the 10k-track scale must
meet.

## Requirements

### Requirement: Natural language query search
The search command MUST accept a free-text natural language query, encode it using the CLAP text encoder, and return ranked results by cosine similarity against stored audio embeddings. Ranking MUST default to cosine similarity against the track-level mean embedding. A `--match-section` flag MUST rank instead by the maximum cosine similarity across a track's individual chunk embeddings.

#### Scenario: Semantic search query
- **WHEN** `curria search "flowing ethereal piano with no vocals"` is run
- **THEN** the top-N most semantically similar tracks are returned, ranked by cosine similarity against their mean embeddings, with score displayed

#### Scenario: Section-level match
- **WHEN** `curria search "tribal drum breakdown" --match-section` is run
- **THEN** tracks are ranked by the highest similarity achieved by any single chunk, and the `offset_secs` of the best-matching chunk is displayed for each result

### Requirement: Configurable result count
The search command MUST accept a `--limit` flag (default: 10) to control how many results are returned.

#### Scenario: Custom result count
- **WHEN** `curria search "dark techno" --limit 25` is run
- **THEN** up to 25 results are returned

### Requirement: Label filter
The search command MUST accept a `--label` flag to restrict results to tracks with a specific predicted or manual label.

#### Scenario: Search within label
- **WHEN** `curria search "sparse and meditative" --label stillness` is run
- **THEN** only tracks labeled `stillness` are searched, ranked by cosine similarity to the query

### Requirement: Metadata filter
The search command MUST accept optional metadata filters: `--bpm-min`, `--bpm-max`, `--key`, `--genre`.

#### Scenario: BPM-filtered search
- **WHEN** `curria search "energetic driving" --bpm-min 120 --bpm-max 135` is run
- **THEN** only tracks with BPM in range [120, 135] are searched

### Requirement: Search result display
Results MUST be displayed as a formatted table showing: rank, title, artist, BPM, key, labels, and similarity score. Values sourced from file tags MUST be visually distinguished from values measured from audio, so that an asserted tag is not mistaken for a measurement. When `--match-section` is used, the matched offset MUST also be displayed.

#### Scenario: Result table output
- **WHEN** a search returns results
- **THEN** a formatted table is printed to stdout with the specified columns

#### Scenario: Tag provenance marked
- **WHEN** a result's BPM or key value was read from file tags rather than measured from audio
- **THEN** the display marks that value as tag-sourced

#### Scenario: Matched offset shown
- **WHEN** a search is run with `--match-section`
- **THEN** each result displays the timestamp of its best-matching chunk

### Requirement: All-embeddings in-memory search
For the 10k-track scale, cosine similarity MUST be computed in-memory by loading embeddings from SQLite at query time. Mean-pool ranking MUST load only track-level mean embeddings. Section-level ranking MUST load per-chunk embeddings. No external vector database is required.

#### Scenario: Sub-second search latency
- **WHEN** a search query is run against a 10k-track library
- **THEN** results are returned in under 1 second on modern hardware

#### Scenario: Section search latency
- **WHEN** a `--match-section` search is run against a 10k-track library with up to 16 chunks per track
- **THEN** results are returned in under 2 seconds on modern hardware

### Requirement: Homogeneity exposed in results
The search command MUST be able to display each result's homogeneity score, indicating whether a track holds a consistent character throughout or varies across its length.

#### Scenario: Homogeneity displayed
- **WHEN** search results are displayed with homogeneity enabled
- **THEN** each result shows its homogeneity score, or a blank value for tracks where it is undefined
