# Spec Delta

## MODIFIED Requirements

### Requirement: Metadata filter
Search MUST accept optional filters over computed audio features: tempo (a BPM range), Camelot key, least dynamics, and whether there is a pulse. Filters MUST operate on computed values rather than tag-derived values, so that filter semantics are uniform across every track in the library, except that a tempo the user set MUST be used in place of the computed one. Tracks whose relevant computed feature is undefined MUST be excluded from results for that filter rather than matched against a substituted value.

#### Scenario: BPM-filtered search
- **WHEN** "energetic driving" is searched for between 120 and 135 BPM
- **THEN** every track in the library is considered using its computed tempo, not only tracks that carry a BPM tag

#### Scenario: Pulseless tracks excluded from tempo filters
- **WHEN** a tempo filter is applied to a library containing tracks with no detectable pulse
- **THEN** those tracks are excluded from the filtered results and are not matched against a fabricated tempo

#### Scenario: Harmonic mixing filter
- **WHEN** "warm melodic" is searched for in Camelot key 8A
- **THEN** only tracks whose computed key maps to that Camelot value are returned

#### Scenario: Pulse presence filter
- **WHEN** "sparse texture" is searched for among tracks without a pulse
- **THEN** only tracks with low `beat_confidence` are returned

#### Scenario: Tempo set by the user
- **WHEN** a track was measured at 142 BPM, the user set it to 71, and a search asks for 65 to 75 BPM
- **THEN** the track is considered
