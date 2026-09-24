## MODIFIED Requirements

<!-- Baseline: these requirements reflect the state after `eliminate-feature-confounds` is
     archived. That change must be archived before this delta is applied. -->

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

## ADDED Requirements

### Requirement: Grounded match explanations
The search command MUST be able to report which computed features contributed to a result's ranking, so that a match can be explained in terms of measurable properties rather than a bare similarity score.

#### Scenario: Explanation displayed
- **WHEN** a search is run with explanations enabled
- **THEN** each result reports the computed features that contributed to its match, such as tempo, onset density and mode

#### Scenario: Explanation omits undefined features
- **WHEN** a result has undefined computed features
- **THEN** those features are omitted from its explanation rather than reported with a substituted value
