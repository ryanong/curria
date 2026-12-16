## ADDED Requirements

### Requirement: Intensity over the length of a track
The analysis pass MUST measure each track's intensity in 60 parts of equal length covering the whole track, each a value from 0 to 100 that combines how loud the part is with how many onsets it has per second. The scale MUST be the same for every track. The track's overall intensity MUST be the mean of its parts. It MUST NOT be an input to the classifier.

#### Scenario: A track that builds
- **WHEN** a track starts as quiet held notes and ends with loud drums
- **THEN** its last parts have higher intensity than its first parts

#### Scenario: Comparable between tracks
- **WHEN** the same audio is analyzed as a track of its own and as part of a library of louder tracks
- **THEN** its intensity is the same in both

#### Scenario: Silence
- **WHEN** a part of a track is silent
- **THEN** that part's intensity is 0

### Requirement: Intensity added to an analyzed library
Intensity MUST be versioned separately from the other audio features. The analysis pass MUST process a track that has no intensity at the current version, without requiring a flag, and MUST NOT change the track's other features when they are current. Training and classification MUST NOT depend on intensity being present. A client MUST be able to tell that a track has no intensity yet.

#### Scenario: Library analyzed before this change
- **WHEN** analysis runs on a library whose tracks have current features and no intensity
- **THEN** every decodable track gets an intensity, and the stored features are unchanged

#### Scenario: Training before analysis
- **WHEN** a model is trained before any track has an intensity
- **THEN** training runs as before

#### Scenario: Interrupted run
- **WHEN** analysis is interrupted and run again
- **THEN** tracks that already have a current intensity are skipped
