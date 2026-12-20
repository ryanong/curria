# Spec Delta

## MODIFIED Requirements

### Requirement: Choose the home library
When no home library is chosen, the screen MUST say so and let the user choose one. Everything that does not need a home MUST still work.

#### Scenario: No home yet
- **WHEN** the user opens Sources with no home chosen
- **THEN** they can choose a Rekordbox library, a Traktor collection or a folder of playlists, and can still update the songs already in curria

#### Scenario: Apple Music on a Mac
- **WHEN** the user opens Sources with no home chosen, on a Mac where a Music library is found
- **THEN** they can also choose Apple Music

#### Scenario: No Apple Music elsewhere
- **WHEN** the user opens Sources with no home chosen, on a computer that is not a Mac
- **THEN** Apple Music is not offered
