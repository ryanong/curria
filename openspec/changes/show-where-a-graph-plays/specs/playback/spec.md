# Spec Delta

## ADDED Requirements

### Requirement: Show where a graph would play from
Pointing at an intensity graph that plays when clicked MUST show a thin white line at the point a click would play from. The line MUST follow the pointer and MUST go when the pointer leaves or something covers the graph. A graph that does not play when clicked MUST NOT show it.

#### Scenario: Point at the player's graph
- **WHEN** the user points three quarters of the way along the graph in the player bar
- **THEN** a white line is there, and clicking plays from three quarters of the way through the song

#### Scenario: Leave the graph
- **WHEN** the pointer leaves the graph
- **THEN** the line is gone

#### Scenario: New songs
- **WHEN** the user points at a graph in the New songs list, where a click opens the song
- **THEN** no line is shown
