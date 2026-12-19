## ADDED Requirements

### Requirement: See and restore ignored genres
The Tags screen MUST list the ignored genre tokens with the number of songs carrying each. The user MUST be able to un-ignore a token, which offers it again for review.

#### Scenario: Un-ignore
- **WHEN** the user un-ignores `Tribal`
- **THEN** `Tribal` leaves the ignored list and is offered for review as a new tag
