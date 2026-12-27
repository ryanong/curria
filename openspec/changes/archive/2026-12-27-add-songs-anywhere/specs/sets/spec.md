# Spec Delta

## MODIFIED Requirements

### Requirement: Arrange by dragging
The user MUST be able to drag a song from the library to any place in the open set or onto any set in the sidebar, drag a song to another place or section, and drag a section to another place. Where it will land MUST be shown while dragging. Everything dragging does MUST also be possible from the keyboard. A song MUST appear at most once in a set.

#### Scenario: From the library
- **WHEN** the user drags a library song between the second and third songs of a section
- **THEN** it becomes the third song of that section

#### Scenario: Already in the set
- **WHEN** the user drags in a song the set already has
- **THEN** the song moves to the new place, and is not added twice

#### Scenario: Dropped elsewhere
- **WHEN** the user lets go of a song outside the set, and not on another set or a tag in the sidebar
- **THEN** no set is changed

#### Scenario: Onto its own entry
- **WHEN** the user drags a song of the open set onto that set in the sidebar
- **THEN** the song keeps its place, and the app says it is already there
