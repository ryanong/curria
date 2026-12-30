# song-tempo Specification

## Purpose

Give every song a BPM the user can trust: the file's own where it has one, otherwise a tempo measured from its audio, and offer to write it to the home only when it is sure.

## Requirements

### Requirement: File BPM first, measured tempo otherwise
Wherever a song's BPM is shown, the app MUST show the tempo the user set for it, if any. Otherwise it MUST show the BPM from the song's file or home when it has one. Otherwise it MUST show the song's measured tempo, rounded to a whole number. A measured tempo graded an estimate MUST be marked as estimated; any other BPM MUST have no mark. Sorting by BPM MUST use the value shown.

#### Scenario: Set by the user
- **WHEN** a song's file says 140 and the user set 70
- **THEN** the song shows 70

#### Scenario: File has a BPM
- **WHEN** a song's file says 124 and analysis measured 62
- **THEN** the song shows 124

#### Scenario: File has none
- **WHEN** a song's file has no BPM and analysis measured a sure 84
- **THEN** the song shows 84, with no mark, in the list, in song details and in the player bar

#### Scenario: Estimated
- **WHEN** a song's file has no BPM and analysis measured 66 as an estimate
- **THEN** the song shows ~66 in the list, in song details and in the player bar

#### Scenario: Estimate replaced by the user
- **WHEN** a song shows ~66 and the user sets it to 68
- **THEN** the song shows 68, with no mark

#### Scenario: No beat found
- **WHEN** a song's file has no BPM and analysis found no beat
- **THEN** the song shows no number

### Requirement: Half or double time chosen from the song's sound
When a song's strongest tempo candidate has a candidate at half or double its tempo, the measured tempo MUST be chosen between the two from the song's own measurements, without a fixed preferred tempo. The choice MUST also be made a second way, from the tempos the user set and the file BPMs of the songs that sound most like it. Songs that sound alike MUST be judged by their listening embeddings, not by personal tags. Only tempos the user set and BPMs read from files or the home MAY take part: BPMs curria wrote MUST NOT. When the two ways disagree, the song's intensity MUST decide.

#### Scenario: Slow song read at double time
- **WHEN** a slow song's candidates are 168 and 84, few onsets fall on each 84 beat, and the songs that sound most like it have file BPMs near 85
- **THEN** its measured tempo is 84

#### Scenario: No half or double candidate
- **WHEN** a song with a clear beat has candidates that hold no half or double of the strongest
- **THEN** its measured tempo is the strongest candidate

#### Scenario: Neighbour corrected by the user
- **WHEN** a song's file says 160, the user set it to 80, and tempos are measured again
- **THEN** it takes part for the songs that sound like it as 80, not 160

#### Scenario: Intensity decides
- **WHEN** an intense song's candidates are 122 and 61, its own measurements choose 61 and the songs that sound like it choose 122
- **THEN** its measured tempo is 122

### Requirement: Measured tempo graded
Each measured tempo MUST be graded sure, estimate or none. It MUST be sure only when both ways of choosing half or double time agree, or there was no choice to make, and the song's beat confidence is at least 0.40. It MUST be an estimate when it is not sure but the beat confidence is at least 0.10. It MUST be none when the beat confidence is below 0.10. A tempo graded none MUST NOT be shown.

#### Scenario: Both agree on a steady beat
- **WHEN** both ways choose 80 and beat confidence is 0.45
- **THEN** the tempo is sure

#### Scenario: Weak beat
- **WHEN** a tempo of 76 is measured and beat confidence is 0.12
- **THEN** the tempo is an estimate

#### Scenario: Ways disagree
- **WHEN** the song's own measurements choose 76, its neighbours choose 152 and beat confidence is 0.50
- **THEN** the tempo intensity chose is an estimate

#### Scenario: Too weak to count
- **WHEN** beat confidence is 0.05
- **THEN** the tempo is none and no number is shown

### Requirement: Measured tempo checked before writing is offered
Before measured tempos may be written to the home, the system MUST report how often sure tempos agree with file BPMs, on songs whose file BPM was held out from the neighbour vote. Agreement MUST be within 1.5 BPM. The write actions, for sure tempos and for estimates, MUST stay unavailable until that agreement is at least 95%. Estimates MUST NOT count towards the agreement.

#### Scenario: Agreement too low
- **WHEN** sure tempos agree with held-out file BPMs on 90% of songs
- **THEN** the report says so and neither write action is offered

### Requirement: BPMs curria writes are remembered
The system MUST record each BPM it writes to the home, and whether it was an estimate. A recorded BPM read back on a later sync MUST NOT be treated as a file BPM when tempo is checked against file BPMs or when neighbours vote, and MUST still be shown as the song's BPM, marked as estimated if it was written as an estimate. A BPM in the home that differs from the one recorded MUST be treated as the home's own.

#### Scenario: Written BPM read back
- **WHEN** curria wrote a sure 84 to a song and a later sync reads 84 from it
- **THEN** the song shows 84, unmarked, and the song is left out of the agreement check and the neighbour vote

#### Scenario: Written estimate read back
- **WHEN** curria wrote 66 to a song as an estimate and a later sync reads 66 from it
- **THEN** the song shows ~66

#### Scenario: Changed in Music since
- **WHEN** curria wrote 66 to a song as an estimate and a later sync reads 68 from it
- **THEN** the song shows 68, with no mark, and takes part as a file BPM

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

### Requirement: Weak beats read with intensity
When a song's beat confidence is at least 0.10 and below 0.30, its measured tempo MUST be the strongest candidate, its half or its double, whichever its intensity suggests. Half or double MUST be considered even when it is not among the candidates.

#### Scenario: Calm song heard at double time
- **WHEN** a calm song's strongest candidate is 126 and its beat confidence is 0.20
- **THEN** its measured tempo is 63

#### Scenario: Intense song kept fast
- **WHEN** an intense song's strongest candidate is 122 and its beat confidence is 0.28
- **THEN** its measured tempo is 122

### Requirement: Intensity and tempo worked out in one pass each
The intensity used to choose a tempo MUST be the one measured from the song's sound without any tempo. The intensity shown MUST then use the tempo shown. The tempo MUST NOT be chosen again from that intensity.

#### Scenario: Estimate changes intensity
- **WHEN** a song scored without a tempo is given an estimate of 63
- **THEN** its shown intensity uses 63, and measuring tempos again still gives 63

#### Scenario: Ambient song
- **WHEN** a song has no beat strong enough to count
- **THEN** its intensity is the one measured without a tempo

### Requirement: Songs with no beat show Ambient
Wherever a song's BPM is shown, a song that has been analyzed and has no tempo to show MUST be shown as Ambient: the symbol ∞ in lists and the player bar, and the word Ambient in song details and in why a search found it. A song not analyzed yet, or too short to look for a beat, MUST show nothing. Sorted by BPM from low to high, songs with no number MUST come before every number. The user MUST be able to set the tempo of an Ambient song, which then shows that number.

#### Scenario: No beat
- **WHEN** a drone with no BPM in its file is analyzed and no beat is found
- **THEN** it shows ∞ in the list and in the player bar, and Ambient in song details

#### Scenario: Slow song with a beat
- **WHEN** a song is measured at a sure 47
- **THEN** it shows 47, not Ambient

#### Scenario: Not analyzed yet
- **WHEN** a new song with no BPM in its file waits to be analyzed
- **THEN** its BPM is blank

#### Scenario: User hears a beat
- **WHEN** a song shows Ambient and the user sets 43
- **THEN** it shows 43

#### Scenario: Smallest window
- **WHEN** the window is 960×600 and a list shows BPM
- **THEN** ∞ and an estimate of three digits are fully visible

### Requirement: Fit beside other songs uses the shown tempo
How well a song fits beside others in a set MUST use the BPM shown for it, whether set by the user, read from its file or measured. An Ambient song MUST be judged as having no known tempo, not as a slow one.

#### Scenario: Estimate at half time
- **WHEN** a song's strongest candidate is 126 and it shows ~63
- **THEN** its fit beside other songs uses 63

#### Scenario: Ambient song
- **WHEN** an Ambient song is suggested to follow a 60 BPM song
- **THEN** its tempo counts neither as a match nor as a clash
