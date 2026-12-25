## MODIFIED Requirements

### Requirement: Intensity over the length of a track
The analysis pass MUST measure each track's intensity in 60 equal parts, each from 0 to 100, combining how percussive, bright, fluctuating and busy with onsets the part is, raised or lowered by its loudness against the rest of the track. The scale MUST be the same for every track. The track's overall intensity MUST be the mean of its parts. It MUST NOT be an input to the classifier.

#### Scenario: A track that builds
- **WHEN** a track starts as quiet held notes and ends with loud drums
- **THEN** its last parts have higher intensity than its first parts

#### Scenario: A passage that gets louder
- **WHEN** the same sound plays quietly in the first half of a track and loudly in the second
- **THEN** the second half has higher intensity than the first

#### Scenario: Held notes against drums at the same loudness
- **WHEN** one track is held notes and another is drums, both at the same level
- **THEN** the held notes have lower intensity than the drums

#### Scenario: Comparable between tracks
- **WHEN** the same audio is analyzed as a track of its own and as part of a library of louder tracks
- **THEN** its intensity is the same in both

#### Scenario: Silence
- **WHEN** a part of a track is silent
- **THEN** that part's intensity is 0

## ADDED Requirements

### Requirement: Intensity ignores how loud a track is mastered
A track's overall volume MUST NOT change its intensity. The scale MUST leave headroom, so that the most intense tracks are not all at 100.

#### Scenario: Volume does not count
- **WHEN** the same track is analyzed as it is and turned down by 12 dB
- **THEN** both curves are the same, within 3 points in every part

#### Scenario: The most intense tracks
- **WHEN** a library holds several very intense tracks
- **THEN** none of them sits at 100 for most of its length
