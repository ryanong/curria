## ADDED Requirements

### Requirement: Songs with the searched tag come first
When the whole of the wanted words equals the name of a personal tag or a saved sound tag, ignoring case, the results MUST list the songs with that tag before all others. For a personal tag, songs with a fit of 4 or 5 MUST come first, then songs with a fit of 3. An unrated suggestion or a fit of 1 or 2 MUST NOT bring a song forward. Within each group, songs MUST keep the order they would have without this requirement. The displayed score MUST remain the similarity to the wanted words.

#### Scenario: A personal tag
- **WHEN** the user searches "still" and has a STILL tag
- **THEN** songs with a STILL fit of 4 or 5 come first, then those with a fit of 3, then the other songs by similarity

#### Scenario: A sound tag
- **WHEN** "piano" is a saved sound tag, switched on by hand for a song that sounds little like it, and the user searches "piano"
- **THEN** that song comes before every song without the piano sound tag

#### Scenario: With an unwanted sound
- **WHEN** the user searches "still -vocals"
- **THEN** STILL songs come first, those most like vocals ranking lower among them

#### Scenario: A tag's name within a description
- **WHEN** the user searches "still water at night"
- **THEN** songs are ranked by similarity alone
