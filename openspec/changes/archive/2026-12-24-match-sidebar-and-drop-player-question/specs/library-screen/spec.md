## REMOVED Requirements

### Requirement: Answer about the playing song
**Reason**: The question repeated what the song details panel and Teach mode ask, and crowded the player bar.
**Migration**: Answer suggestions in the song details panel or in Teach mode.

## ADDED Requirements

### Requirement: Tag the playing song
The player MUST let the user add any existing tag or a new one to the playing song, and MUST let the user undo the last rating.

#### Scenario: New tag
- **WHEN** the user adds a tag that does not exist yet
- **THEN** the tag is created and the song belongs to it

#### Scenario: No question in the player
- **WHEN** the playing song has an unrated suggestion
- **THEN** the player bar does not ask about it
