# Spec Delta

## ADDED Requirements

### Requirement: Set the tempo in the panel
Choosing the tempo in the panel MUST let the user type a BPM or tap it, in every area. Return MUST save it, and Esc MUST leave it as it was. A number that is not from 30 to 300 MUST NOT be saved, and the panel MUST say why. When the user has set the tempo, the panel MUST offer "Use original". Selecting another song MUST close it without saving.

#### Scenario: Type a tempo
- **WHEN** a song shows 142, and the user chooses its tempo, types 71 and presses Return
- **THEN** the song shows 71, and its intensity shape changes to match

#### Scenario: Song without a tempo
- **WHEN** a song shows no tempo
- **THEN** its tempo can still be chosen and set

#### Scenario: Out of range
- **WHEN** the user types 7 and presses Return
- **THEN** nothing is saved, and the panel says a tempo is from 30 to 300 BPM

#### Scenario: Use original
- **WHEN** the user set 71 on a song measured at 142 and chooses "Use original"
- **THEN** the song shows 142 and "Use original" is gone

### Requirement: Tap the tempo
While the tempo is being set, a Tap button and the T key MUST each count a beat. From the fourth tap, the BPM of the taps so far MUST fill the field, rounded to a whole number, and be updated with each tap. A pause of more than 3 seconds MUST start the count again. Tapping MUST NOT save by itself, and MUST NOT pause or move the song that is playing.

#### Scenario: Tap along
- **WHEN** the user taps eight times, half a second apart
- **THEN** the field says 120, and the song's tempo changes only when they save

#### Scenario: Too few taps
- **WHEN** the user has tapped three times
- **THEN** the field has not changed

#### Scenario: Start again
- **WHEN** the user taps six times, waits 4 seconds, and taps again
- **THEN** the earlier taps no longer count
