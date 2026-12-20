## MODIFIED Requirements

### Requirement: Choose the home library
When no home library is chosen, the screen MUST say so and let the user choose one. When one is chosen, the screen MUST offer to change it, listing the same choices. Everything that does not need a home MUST still work.

#### Scenario: No home yet
- **WHEN** the user opens Sources with no home chosen
- **THEN** they can choose a Rekordbox library, a Traktor collection, Apple Music or a folder of playlists, and can still update the songs already in curria

#### Scenario: Change the home
- **WHEN** the home is a folder of playlists and the user chooses Change home library, then Apple Music
- **THEN** Apple Music is the home, and the next update reads it

## ADDED Requirements

### Requirement: What the last read found
The home library's card MUST show how many songs the last read added, changed and removed.

#### Scenario: After a read
- **WHEN** the last read found 12 new songs, 3 changed and 1 removed
- **THEN** the card shows New songs 12, Tags changed 3, Removed 1
