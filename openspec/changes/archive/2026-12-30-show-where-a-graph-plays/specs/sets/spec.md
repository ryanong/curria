# Spec Delta

## MODIFIED Requirements

### Requirement: Hover the picture
Pointing at the set picture MUST name the song there, with its artist. It MUST show how much of the set has played on the left of the line under the pointer, and how much is left on its right. Near either end both times MUST stay whole, within the picture and in that order.

#### Scenario: Halfway
- **WHEN** the user points at the middle of a 70-minute set
- **THEN** the app names the song there, with 35 min on the left of the line and 35 min on its right

#### Scenario: At the start
- **WHEN** the user points at the very start of a 70-minute set
- **THEN** 0 min and 70 min can both be read
