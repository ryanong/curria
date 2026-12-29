# Spec Delta

## MODIFIED Requirements

### Requirement: Intensity over the length of a track
Each track's intensity MUST be given in 60 equal parts, each from 0 to 100. Its shape MUST follow how percussive, bright, fluctuating and busy with onsets each part is, and its loudness against the rest of the track. Its level MUST follow the whole track's onsets, fullness, percussiveness and shown tempo. The scale MUST be the same for every track. The overall intensity MUST be the mean of the parts. It MUST NOT be an input to the classifier.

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
- **WHEN** the same audio is analyzed as a track of its own and as part of a library of louder tracks, and shows the same tempo in both
- **THEN** its intensity is the same in both

#### Scenario: Silence
- **WHEN** a part of a track is silent
- **THEN** that part's intensity is 0

#### Scenario: Sparse against full
- **WHEN** two tracks are alike in onsets, percussiveness and tempo, and one is sparse hits with space between them while the other is full
- **THEN** the sparse track has lower overall intensity

## ADDED Requirements

### Requirement: Intensity follows the shown tempo
A track's intensity level MUST use the tempo the app shows for it. A faster tempo MUST NOT lower it. A track with no shown tempo MUST be scored without tempo, not as a slow track. A change of the shown tempo MUST change the intensity without analyzing the track again.

#### Scenario: Slow against fast
- **WHEN** two tracks measure the same apart from tempo, one showing 75 BPM and the other 125
- **THEN** the slower one has lower overall intensity

#### Scenario: No tempo
- **WHEN** a track shows no tempo
- **THEN** its overall intensity is higher than if it showed 60 BPM

#### Scenario: BPM corrected
- **WHEN** a track's BPM is changed from 140 to 70
- **THEN** its intensity is lower the next time it is listed, and it is not waiting to be analyzed

### Requirement: Correcting the level keeps the shape
Moving a track to its level MUST keep the order of its parts: a part measured as more intense than another MUST NOT end up less intense. Parts that sound MUST stay above 0, and a raised track MUST keep its differences near the top.

#### Scenario: Ups and downs stay
- **WHEN** a track's graph is moved to a higher or lower level
- **THEN** its peaks and dips are in the same places

#### Scenario: A track lowered a long way
- **WHEN** a track is lowered by more than its quietest sounding part measured
- **THEN** that part is still above 0 and the parts above it still differ from it
