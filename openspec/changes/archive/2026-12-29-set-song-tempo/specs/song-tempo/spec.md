# Spec Delta

## MODIFIED Requirements

### Requirement: File BPM first, measured tempo otherwise
Wherever a song's BPM is shown, the app MUST show the tempo the user set for it, if any. Otherwise it MUST show the BPM from the song's file or home when it has one. Otherwise it MUST show the song's measured tempo, rounded to a whole number and without any mark. A song with none of these MUST show no BPM. Sorting by BPM MUST use the value shown.

#### Scenario: Set by the user
- **WHEN** a song's file says 140 and the user set 70
- **THEN** the song shows 70

#### Scenario: File has a BPM
- **WHEN** a song's file says 124 and analysis measured 62
- **THEN** the song shows 124

#### Scenario: File has none
- **WHEN** a song's file has no BPM and analysis measured 84
- **THEN** the song shows 84, with no mark, in the list, in song details and in the player bar

#### Scenario: No beat found
- **WHEN** a song's file has no BPM and analysis found no beat
- **THEN** the song shows no BPM

### Requirement: Half or double time chosen from the song's sound
When a song's strongest tempo candidate has a candidate at half or double its tempo, the measured tempo MUST be chosen between the two from the song's own measurements, without a fixed preferred tempo. The choice MUST also be made a second way, from the tempos the user set and the file BPMs of the songs that sound most like it. Songs that sound alike MUST be judged by their listening embeddings, not by personal tags. Only tempos the user set and BPMs read from files or the home MAY take part: measured BPMs curria wrote MUST NOT.

#### Scenario: Slow song read at double time
- **WHEN** a slow song's candidates are 168 and 84, few onsets fall on each 84 beat, and the songs that sound most like it have file BPMs near 85
- **THEN** its measured tempo is 84

#### Scenario: No half or double candidate
- **WHEN** a song's candidates hold no half or double of the strongest
- **THEN** its measured tempo is the strongest candidate

#### Scenario: Neighbour corrected by the user
- **WHEN** a song's file says 160, the user set it to 80, and tempos are measured again
- **THEN** it takes part for the songs that sound like it as 80, not 160

## ADDED Requirements

### Requirement: The user can set a song's tempo
A client MUST be able to set a song's tempo to a whole number from 30 to 300 BPM, and to take it back. The tempo MUST apply to every copy of the song. It MUST survive updates, re-analysis and restarts, and MUST NOT change the file or the home. Taking it back MUST restore the BPM the song would otherwise show.

#### Scenario: Update after setting
- **WHEN** the user set a song to 70 and an update reads 140 from its file
- **THEN** the song still shows 70

#### Scenario: Copies
- **WHEN** a song is in the library twice and the user sets one copy to 70
- **THEN** both copies show 70

#### Scenario: Taken back
- **WHEN** the user takes back the 70 they set on a song whose file says 140
- **THEN** the song shows 140

### Requirement: A set tempo is used everywhere
Once the user sets or takes back a tempo, everything that uses the song's tempo MUST use the new one without analyzing the song again and without an update: its intensity, its place when sorted by BPM or intensity, how it fits beside other songs in a set, and searches by BPM. The classifier MUST NOT use it. Songs that sound like it MUST be reconsidered at the next update.

#### Scenario: Intensity follows
- **WHEN** the user changes a song from 140 to 70 in its details
- **THEN** its intensity there and in the open list is lower at once

#### Scenario: Suggestions follow
- **WHEN** a set lists songs to follow the selected one, and the user changes that song's tempo
- **THEN** the suggestions are worked out again with the new tempo

#### Scenario: Tags unchanged
- **WHEN** the user sets a song's tempo
- **THEN** its suggested personal tags and their likeness are the same as before
