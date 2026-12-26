# song-tempo Specification

## Purpose

Give every song a BPM the user can trust: the file's own where it has one, otherwise a measured tempo marked as measured, and offer to write it to the home only when it is sure.

## Requirements

### Requirement: File BPM first, measured tempo otherwise
Wherever a song's BPM is shown, the app MUST show the BPM from the song's file or home when it has one. Otherwise it MUST show the song's measured tempo, rounded to a whole number and marked so that it cannot be mistaken for a file BPM. A song with no file BPM and no measured tempo MUST show no BPM. Sorting by BPM MUST use the value shown.

#### Scenario: File has a BPM
- **WHEN** a song's file says 124 and analysis measured 62
- **THEN** the song shows 124, unmarked

#### Scenario: File has none
- **WHEN** a song's file has no BPM and analysis measured 84
- **THEN** the song shows 84, marked as measured, in the list and in song details

#### Scenario: No beat found
- **WHEN** a song's file has no BPM and analysis found no beat
- **THEN** the song shows no BPM

### Requirement: Half or double time chosen from the song's sound
When a song's strongest tempo candidate has a candidate at half or double its tempo, the measured tempo MUST be chosen between the two from the song's own measurements, without a fixed preferred tempo. The choice MUST also be made a second way, from the file BPMs of the songs that sound most like it. Songs that sound alike MUST be judged by their listening embeddings, not by personal tags. Only BPMs read from files or the home MAY take part: BPMs curria wrote MUST NOT.

#### Scenario: Slow song read at double time
- **WHEN** a slow song's candidates are 168 and 84, few onsets fall on each 84 beat, and the songs that sound most like it have file BPMs near 85
- **THEN** its measured tempo is 84

#### Scenario: No half or double candidate
- **WHEN** a song's candidates hold no half or double of the strongest
- **THEN** its measured tempo is the strongest candidate

### Requirement: Measured tempo graded
Each measured tempo MUST be graded sure, estimate or none. It MUST be sure only when both ways of choosing half or double time agree, or there was no choice to make, and the song's beat confidence is at least 0.40. It MUST be an estimate when it is not sure but a tempo was measured. It MUST be none when no beat was found, or when the two ways of choosing disagree. A tempo graded none MUST NOT be shown.

#### Scenario: Both agree on a steady beat
- **WHEN** both ways choose 80 and beat confidence is 0.45
- **THEN** the tempo is sure

#### Scenario: Weak beat
- **WHEN** both ways choose 76 and beat confidence is 0.38
- **THEN** the tempo is an estimate

#### Scenario: Ways disagree
- **WHEN** the song's own measurements choose 76 and its neighbours choose 152
- **THEN** the tempo is none and no BPM is shown

### Requirement: Measured tempo checked before writing is offered
Before measured tempos may be written to the home, the system MUST report how often sure tempos agree with file BPMs, on songs whose file BPM was held out from the neighbour vote. Agreement MUST be within 1.5 BPM. The write action MUST stay unavailable until that agreement is at least 95%.

#### Scenario: Agreement too low
- **WHEN** sure tempos agree with held-out file BPMs on 90% of songs
- **THEN** the report says so and the write action is not offered

### Requirement: BPMs curria writes are remembered
The system MUST record each BPM it writes to the home. A recorded BPM read back on a later sync MUST NOT be treated as a file BPM when tempo is checked against file BPMs or when neighbours vote, and MUST still be shown as the song's BPM.

#### Scenario: Written BPM read back
- **WHEN** curria wrote 84 to a song and a later sync reads 84 from it
- **THEN** the song shows 84, unmarked, and the song is left out of the agreement check and the neighbour vote
