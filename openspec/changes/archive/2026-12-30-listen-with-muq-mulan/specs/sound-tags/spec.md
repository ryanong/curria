# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Membership by CLAP likeness`
- TO: `### Requirement: Membership by likeness`

## MODIFIED Requirements

### Requirement: Membership by likeness
A song MUST have a sound tag exactly when its likeness to the term is at or above the term's threshold, unless the user switched that sound tag on or off for that song. Membership MUST apply as soon as the sound tag is saved, and to a new song as soon as its embedding exists.

#### Scenario: Saved
- **WHEN** the user saves "tribal drums" and 214 songs are at or above its threshold
- **THEN** those 214 songs have the sound tag immediately

#### Scenario: New song
- **WHEN** a new song is ingested and its likeness to a saved term is above the threshold
- **THEN** it has that sound tag once ingestion finishes
