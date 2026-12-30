# Spec Delta

## ADDED Requirements

### Requirement: See how much of the set has played
While a song of the open set is loaded, playing or paused, the set's picture MUST show how much of the set has played on the left of the line where the song is, and how much is left on its right. Near either end both times MUST stay whole and within the picture. While the user points at the picture, these times MUST be hidden, and only those beside the line under the pointer shown.

#### Scenario: Halfway
- **WHEN** a 70-minute set is playing and has reached its middle
- **THEN** the picture shows 35 min on the left of the line and 35 min on its right

#### Scenario: Pointing elsewhere
- **WHEN** a song of the set is playing and the user points at another place in the picture
- **THEN** the times are beside the line under the pointer, and the playing song keeps its line without times

#### Scenario: The pointer leaves
- **WHEN** the pointer leaves the picture
- **THEN** the times are back beside the line where the song is

#### Scenario: A song from outside the set
- **WHEN** the loaded song is not in the open set
- **THEN** the picture shows no line and no times until the user points at it
