## ADDED Requirements

### Requirement: Name matches beside a set
With a song selected in the set, a search's name matches MUST NOT be narrowed by fit or by being in the set. Each MUST show how it fits the selected song. A song already in the set MUST be marked with its place. Sets MUST NOT be listed. Sound results MUST still be narrowed as suggestions are.

#### Scenario: A name match that does not fit
- **WHEN** the user chooses More intense and searches "orion", and Orion II is calmer
- **THEN** Orion II is listed among name matches, shown as calmer

#### Scenario: A name match already in the set
- **WHEN** the user searches "orion" and Orion is song 3 of the set
- **THEN** Orion is listed, marked as in the set at song 3

#### Scenario: No sets beside a set
- **WHEN** the user searches "sunday" beside a set
- **THEN** the set Sunday Wave is not listed
