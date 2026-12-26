# Spec Delta

## MODIFIED Requirements

### Requirement: Next and previous follow the list played from
Starting a song from a list MUST make next and previous follow that list, in the order it was shown, until a song is started from another list. Opening another screen, searching or sorting MUST NOT change it. At either end of the list, next or previous MUST do nothing. While New songs is open, next and previous MUST move between the songs being asked about instead.

#### Scenario: Another screen is open
- **WHEN** the user plays a song from the Library, opens Sources and asks for the next song
- **THEN** the song below it in the Library plays

#### Scenario: Sorted list
- **WHEN** the Library is sorted by tempo and the user plays a song and asks for the next
- **THEN** the song below it in tempo order plays

#### Scenario: From a set
- **WHEN** the user plays the third song of a set and asks for the next song
- **THEN** the fourth song of the set plays, not a suggestion

#### Scenario: Last song
- **WHEN** the last song of the list is loaded and the user asks for the next song
- **THEN** nothing changes

#### Scenario: A song that has gone
- **WHEN** the next song in the list is no longer in the library
- **THEN** the one after it plays

#### Scenario: From a tag's Suggestions
- **WHEN** the user plays the second suggestion of a tag and asks for the next song
- **THEN** the third suggestion plays
