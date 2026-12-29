# Spec Delta

## MODIFIED Requirements

### Requirement: Open set follows an update
When an update changes the songs of the open set, the set on screen MUST show the change without being opened again, and MUST stay editable. When the update leaves the set as it was, the selected song and undo MUST be kept.

#### Scenario: A returning song in the open set
- **WHEN** the open set holds the new copy of a missing song, and an update matches the two
- **THEN** the set shows the returning song in that place, and the next edit is saved

#### Scenario: Nothing changed
- **WHEN** an update finishes without changing the open set
- **THEN** the selected song stays selected, and the last edit can still be undone

## ADDED Requirements

### Requirement: Hidden songs in a set
Hiding a song MUST leave it in every set it is in, in its place. The set MUST show it dimmed and marked hidden. It MUST still play with the set, count in its number of songs and length, and be sent to the home with it.

#### Scenario: Hide a song of a set
- **WHEN** Love Song is the third song of Friday and the user hides it
- **THEN** it is still Friday's third song, dimmed and marked hidden, and Friday's length is unchanged

#### Scenario: Send the set
- **WHEN** the user sends Friday to the home and approves the change
- **THEN** the new playlist has Love Song in its place
