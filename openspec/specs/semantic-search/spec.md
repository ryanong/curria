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
The search command MUST accept a `--label` flag to restrict results to tracks that belong to a label, fully or partly: tracks whose row for the label has fit ≥ 3, or is a `suggested` row with no fit. Rows with fit ≤ 2 MUST NOT match. Results MUST show which tracks belong only partly.

#### Scenario: Search within label
- **WHEN** `curria search "sparse and meditative" --label stillness` is run
- **THEN** only tracks with a stillness fit of 3, 4 or 5, or an unrated stillness suggestion, are searched, ranked by cosine similarity to the query

#### Scenario: Partly shown as partly
- **WHEN** a track with stillness fit 3 is in the results of a search with `--label stillness`
- **THEN** it is shown as partly stillness

#### Scenario: Rejected track excluded
- **WHEN** a track's stillness row has fit 1 and `curria search "quiet" --label stillness` is run
- **THEN** the track is not in the results

### Requirement: Metadata filter
The search command MUST accept optional filters over computed audio features: `--tempo` (BPM range), `--camelot`, `--min-dynamics`, and `--has-pulse`. Filters MUST operate on computed values rather than tag-derived values, so that filter semantics are uniform across every track in the library. The existing `--bpm-min` and `--bpm-max` flags MUST filter on computed tempo. Tracks whose relevant computed feature is undefined MUST be excluded from results for that filter rather than matched against a substituted value.

#### Scenario: BPM-filtered search
- **WHEN** `curria search "energetic driving" --bpm-min 120 --bpm-max 135` is run
- **THEN** every track in the library is considered using its computed tempo, not only tracks that carry a BPM tag

#### Scenario: Pulseless tracks excluded from tempo filters
- **WHEN** a tempo filter is applied to a library containing tracks with no detectable pulse
- **THEN** those tracks are excluded from the filtered results and are not matched against a fabricated tempo

#### Scenario: Harmonic mixing filter
- **WHEN** `curria search "warm melodic" --camelot 8A` is run
- **THEN** only tracks whose computed key maps to that Camelot value are returned

#### Scenario: Pulse presence filter
- **WHEN** `curria search "sparse texture" --has-pulse false` is run
- **THEN** only tracks with low `beat_confidence` are returned

### Requirement: Search result display
Results MUST be displayed as a formatted table showing: rank, title, artist, BPM, key, labels, and similarity score. Where both a computed value and a tag-derived value exist for the same property, both MUST be displayable and MUST be distinguishable by provenance, so that disagreement between them is visible rather than hidden. When `--match-section` is used, the matched offset MUST also be displayed.

#### Scenario: Result table output
- **WHEN** a search returns results
- **THEN** a formatted table is printed to stdout with the specified columns

#### Scenario: Tag provenance marked
- **WHEN** a result's BPM or key value was read from file tags rather than measured from audio
- **THEN** the display marks that value as tag-sourced

#### Scenario: Computed and tagged values both shown
- **WHEN** a track has both a tag-derived BPM and a computed tempo, and the two disagree
- **THEN** both values are displayable and marked by provenance so the disagreement is visible to the user

#### Scenario: Computed value shown where no tag exists
- **WHEN** a track has a computed tempo but no BPM tag
- **THEN** the computed value is displayed and marked as computed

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

### Requirement: Grounded match explanations
The search command MUST be able to report which computed features contributed to a result's ranking, so that a match can be explained in terms of measurable properties rather than a bare similarity score.

#### Scenario: Explanation displayed
- **WHEN** a search is run with explanations enabled
- **THEN** each result reports the computed features that contributed to its match, such as tempo, onset density and mode

#### Scenario: Explanation omits undefined features
- **WHEN** a result has undefined computed features
- **THEN** those features are omitted from its explanation rather than reported with a substituted value

