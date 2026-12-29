# Spec Delta

## ADDED Requirements

### Requirement: A click does not change the keys
After a click on a song's row or on a button in it, Space, ←, →, ↑, ↓ and Return MUST do what they do before any click. Return MUST play the selected song and MUST NOT pause it or press the clicked button again. An open menu MUST keep the arrow keys and Return for itself.

#### Scenario: Jump after clicking a row
- **WHEN** a song is playing, the user clicks another song's row and presses →
- **THEN** the playing song jumps 10 seconds forward

#### Scenario: Return after clicking a play button
- **WHEN** the user clicks the play button of Vernal, selects Muladhara with ↓ and presses Return
- **THEN** Muladhara plays from the start

#### Scenario: Return on the playing song
- **WHEN** Vernal is selected, the user clicks its play button and presses Return
- **THEN** Vernal plays from the start and is not paused

#### Scenario: Space after clicking a play button
- **WHEN** Muladhara is playing after the user last clicked the play button of Vernal, and the user presses Space
- **THEN** Muladhara pauses

#### Scenario: In a menu
- **WHEN** a song's menu is open on an item with a submenu and the user presses →
- **THEN** the submenu opens and the playing song does not jump
