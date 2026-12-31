# Spec Delta

## ADDED Requirements

### Requirement: Make sound tags during the import
The sounds step MUST let the user describe a sound or start from a suggestion, move its line and save it, as on the page for a new sound tag. Saving MUST return to the start of the step, which MUST list the sound tags made so far, so the user can make another.

#### Scenario: Two sounds
- **WHEN** the user saves "piano house" and then "singing bowls" in the sounds step
- **THEN** both are listed as made, and the last button counts 2 sound tags
