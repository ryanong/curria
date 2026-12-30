# Spec Delta

## REMOVED Requirements

### Requirement: Tag the playing song
**Reason**: Adding a tag took room in the player bar and is offered elsewhere.
**Migration**: Tag the song from song details or its menu.

## ADDED Requirements

### Requirement: The player shows tags without changing them
The player bar MUST show the playing song's tags. It MUST NOT offer to add or take back a tag, and MUST NOT ask about a suggestion.

#### Scenario: No question in the player
- **WHEN** the playing song has an unrated suggestion
- **THEN** the player bar does not ask about it
