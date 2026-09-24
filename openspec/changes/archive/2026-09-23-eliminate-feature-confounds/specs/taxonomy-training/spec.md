## MODIFIED Requirements

### Requirement: Multi-label linear classifier training
The system MUST train a linear classifier head (512 → num_labels, sigmoid activation) using binary cross-entropy loss over the stored track-level CLAP embeddings of labeled tracks. The classifier feature vector MUST consist solely of audio-derived values. Tag-derived metadata — including but not limited to BPM, musical key, genre, year and loudness read from file tags — MUST NOT be included in the classifier feature vector under any flag or configuration.

A feature MAY be included in the classifier feature vector only if it is available for every track by construction. Since tag availability is determined by file provenance rather than by audio content, no tag-derived field can satisfy this condition.

#### Scenario: Successful training
- **WHEN** `curria train` is run with labeled tracks that all have stored embeddings
- **THEN** a linear classifier is trained over 512-dimensional audio-derived feature vectors and saved to the database, with per-label training accuracy reported

#### Scenario: Tag metadata excluded from features
- **WHEN** the feature vector is constructed for a track that has BPM, key and genre tags present
- **THEN** the feature vector has exactly 512 dimensions and is bit-identical to the vector built for the same embedding with all tags absent

#### Scenario: Missing embeddings warning
- **WHEN** some labeled tracks do not yet have stored embeddings
- **THEN** the user is warned and prompted to run `curria ingest` first; training is aborted

#### Scenario: Stale embeddings rejected
- **WHEN** some labeled tracks have embeddings at an older analyzer version
- **THEN** the user is warned and directed to run `curria ingest` to bring them current; training is aborted

## ADDED Requirements

### Requirement: Stratified accuracy reporting
After training, the system MUST report held-out accuracy stratified by file format and by duration bucket, in addition to the overall figure. Stratified reporting exists so that divergence across strata — which indicates the model is reading file provenance or duration rather than audio content — is visible to the user.

#### Scenario: Format-stratified report
- **WHEN** training completes on a library containing both mp3 and m4a files
- **THEN** held-out accuracy is reported for mp3 tracks and m4a tracks separately alongside the overall figure

#### Scenario: Duration-stratified report
- **WHEN** training completes on a library with a wide duration range
- **THEN** held-out accuracy is reported per duration bucket alongside the overall figure

### Requirement: Tag-derived values retained as validation data
Tag-derived BPM and key MUST remain available for validation of future computed estimators. The system MUST NOT delete or overwrite tag-derived values when computed equivalents are introduced.

#### Scenario: Tag values preserved
- **WHEN** a track has a BPM value read from its file tags
- **THEN** that value remains queryable and is not consumed, altered, or removed by training or classification
