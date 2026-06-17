## ADDED Requirements

### Requirement: Natural language query search
The search command MUST accept a free-text natural language query, encode it using the CLAP text encoder, and return ranked results by cosine similarity against stored audio embeddings.

#### Scenario: Semantic search query
- **WHEN** `curria search "flowing ethereal piano with no vocals"` is run
- **THEN** the top-N most semantically similar tracks are returned, ranked by cosine similarity, with score displayed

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
Results MUST be displayed as a formatted table showing: rank, title, artist, BPM, key, labels, and similarity score.

#### Scenario: Result table output
- **WHEN** a search returns results
- **THEN** a formatted table is printed to stdout with the specified columns

### Requirement: All-embeddings in-memory search
For the 10k-track scale, cosine similarity MUST be computed in-memory by loading all embeddings from SQLite at query time. No external vector database is required.

#### Scenario: Sub-second search latency
- **WHEN** a search query is run against a 10k-track library
- **THEN** results are returned in under 1 second on modern hardware
