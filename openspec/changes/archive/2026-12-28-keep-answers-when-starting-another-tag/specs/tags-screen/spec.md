# Spec Delta

## MODIFIED Requirements

### Requirement: Start a tag from anywhere
The + beside Personal tags in the sidebar MUST open the first step of creating a tag, with nothing filled in, as Create a tag and the menu bar do, whichever screen is open. Answers given for a tag still being taught MUST be saved first.

#### Scenario: From another screen
- **WHEN** a set is open and the user presses the + beside Personal tags
- **THEN** the first step of creating a tag is shown

#### Scenario: From the tags page
- **WHEN** the tags page is open and the user presses the +
- **THEN** the first step of creating a tag is shown

#### Scenario: While teaching a tag
- **WHEN** the user has answered two songs Yes for the new tag SUNRISE and presses the +
- **THEN** SUNRISE exists with those two songs, and the first step of creating a tag is shown with nothing filled in

#### Scenario: While teaching a tag with no answers
- **WHEN** the user has named a tag, answered no song and presses the +
- **THEN** no tag is created, and the first step of creating a tag is shown with nothing filled in

## ADDED Requirements

### Requirement: Answers that cannot be saved stay
When the user starts another tag and the answers of the tag being taught cannot be saved, that tag MUST stay open with its answers, and the app MUST say why.

#### Scenario: The name was taken
- **WHEN** the user has answered songs for the new tag SUNRISE, another tag called SUNRISE has been made since, and the user presses the +
- **THEN** the tag being taught stays open at its name, saying there is already a tag called SUNRISE, with its answers kept

#### Scenario: Saving fails
- **WHEN** saving the answers fails after the user presses the +
- **THEN** the tag being taught stays open with its answers, and the error is shown
