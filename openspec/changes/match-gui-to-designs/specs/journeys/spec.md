## ADDED Requirements

### Requirement: Rename and duplicate a set
The set's menu MUST offer Rename, Duplicate and Delete set. Duplicate MUST make a new set with the same sections and songs in the same order, named after the original.

#### Scenario: Duplicate
- **WHEN** the user duplicates "Sunday Wave"
- **THEN** a set "Sunday Wave copy" exists with the same sections and songs, and the original is unchanged

### Requirement: Suggest what comes next
The suggestions panel MUST ask "What comes next?" and let the user choose between songs to follow the selected song and songs to go between it and the next. It MUST show the song or songs it is fitting to, with their key and tempo.

#### Scenario: Between two songs
- **WHEN** the user picks a song that has a song after it and chooses "Between this and next"
- **THEN** both songs are shown, and the suggestions suit both
