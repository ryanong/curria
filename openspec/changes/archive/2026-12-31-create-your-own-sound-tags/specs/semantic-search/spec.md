# Spec Delta

## MODIFIED Requirements

### Requirement: Unwanted tags are excluded
An unwanted term that equals a tag name, ignoring case, MUST exclude every track whose fit for that tag is 4 or 5. Tracks with only an unrated suggestion for the tag MUST stay. An unwanted term that equals a saved sound tag's name, ignoring case, MUST exclude every track that has that sound tag. A query whose only terms are unwanted tags MUST fail with a message asking for a description of the wanted sound.

#### Scenario: Exclude a tag
- **WHEN** the query is `slow warm piano -still` and the library has a STILL tag
- **THEN** no track with a STILL fit of 4 or 5 is in the results

#### Scenario: Suggestion does not exclude
- **WHEN** a track has only an unrated STILL suggestion
- **THEN** it can still appear in the results

#### Scenario: Nothing to rank by
- **WHEN** the query is `-STILL`
- **THEN** search fails and asks for a description of the wanted sound

#### Scenario: Exclude a sound tag
- **WHEN** "tribal drums" is a saved sound tag and the query is `deep and warm -"tribal drums"`
- **THEN** no track with the tribal drums sound tag is in the results

#### Scenario: Unsaved vocabulary term stays a sound
- **WHEN** "piano" is neither a tag nor a saved sound tag, and the query contains `-piano`
- **THEN** tracks like piano rank lower and none are removed
