# Spec Delta

## ADDED Requirements

### Requirement: Suggestions only beside an open set
"What comes next?", its choices, and the narrowing, order and key marks that go with it MUST appear only beside an open set. Anywhere else, songs MUST be listed as if no song were selected in a set.

#### Scenario: Back to Library
- **WHEN** the user selects a song in a set, chooses Calmer and opens Library
- **THEN** Library lists every song, without "What comes next?"

#### Scenario: Back to the set
- **WHEN** the user then opens the set again
- **THEN** its song is still selected and the suggestions are back

### Requirement: Name matches beside a set look like suggestions
Beside a set, a name match MUST use the suggestions' row and columns, including the add button. Its second line MUST say how it fits the selected song and, when it is in the set, its place there.

#### Scenario: Add a name match
- **WHEN** the user searches "orion" beside a set and presses Orion II's add button
- **THEN** Orion II is added to the set as a suggestion would be

#### Scenario: Already in the set
- **WHEN** Orion is song 3 of the set and is a name match
- **THEN** its second line says "in set · song 3" and its button takes it out
