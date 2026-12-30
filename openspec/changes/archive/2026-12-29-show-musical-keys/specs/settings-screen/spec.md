# Spec Delta

## MODIFIED Requirements

### Requirement: Settings shows its sections
The Settings screen MUST show, in order, About, Sound, Song keys, Readiness bar, Library and Models. It MUST fit the smallest window, 960 by 600, by scrolling.

#### Scenario: Opening Settings
- **WHEN** the user opens Settings
- **THEN** the About, Sound, Song keys, Readiness bar, Library and Models sections are shown in that order

## ADDED Requirements

### Requirement: Song keys can be chosen
The Song keys section MUST offer Camelot, Musical and Both, each with an example, and mark the one chosen.

#### Scenario: Choose both
- **WHEN** Camelot is chosen and the user chooses Both
- **THEN** Both is marked, and songs show both keys
