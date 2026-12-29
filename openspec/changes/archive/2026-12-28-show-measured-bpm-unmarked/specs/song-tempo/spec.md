# Spec Delta

## MODIFIED Requirements

### Requirement: File BPM first, measured tempo otherwise
Wherever a song's BPM is shown, the app MUST show the BPM from the song's file or home when it has one. Otherwise it MUST show the song's measured tempo, rounded to a whole number and without any mark. A song with no file BPM and no measured tempo MUST show no BPM. Sorting by BPM MUST use the value shown.

#### Scenario: File has a BPM
- **WHEN** a song's file says 124 and analysis measured 62
- **THEN** the song shows 124

#### Scenario: File has none
- **WHEN** a song's file has no BPM and analysis measured 84
- **THEN** the song shows 84, with no mark, in the list, in song details and in the player bar

#### Scenario: No beat found
- **WHEN** a song's file has no BPM and analysis found no beat
- **THEN** the song shows no BPM
