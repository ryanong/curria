# Spec Delta

## ADDED Requirements

### Requirement: Open set follows an update
When an update changes the songs of the open set, the set on screen MUST show the change without being opened again, and MUST stay editable. When the update leaves the set as it was, the selected song and undo MUST be kept.

#### Scenario: A returning song in the open set
- **WHEN** the open set holds the new copy of a hidden song, and an update matches the two
- **THEN** the set shows the returning song in that place, and the next edit is saved

#### Scenario: Nothing changed
- **WHEN** an update finishes without changing the open set
- **THEN** the selected song stays selected, and the last edit can still be undone
