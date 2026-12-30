# Spec Delta

## MODIFIED Requirements

### Requirement: Go to a song's artist or album
A song's menu MUST offer Go to artist and Go to album, which open the Library narrowed to that artist's songs or that album's, with the song still selected, no search and no filter on. An item MUST be disabled when the song does not say its artist or album. Artist names MUST match whole, ignoring case. Albums with the same title by different artists MUST be kept apart.

#### Scenario: From a set
- **WHEN** the user right-clicks Little Heart by Harold Budd in a set and chooses Go to artist
- **THEN** the Library opens with only Harold Budd's songs, and Little Heart is selected

#### Scenario: No album
- **WHEN** a song has no album
- **THEN** Go to album is disabled in its menu

#### Scenario: Same title
- **WHEN** two artists each have an album called Remixes and the user goes to one
- **THEN** only that artist's Remixes is listed
