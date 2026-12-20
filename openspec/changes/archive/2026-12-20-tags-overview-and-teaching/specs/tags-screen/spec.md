## MODIFIED Requirements

### Requirement: Teach by description
The user MUST be able to describe the tag in their own words and get the closest songs in the library as the main list, play each, and answer Yes, Partly or No in the list, changing or clearing an answer at any time. Keys 1, 2 and 3 MUST answer Yes, Partly and No for the selected song and select the next one. Changing the description MUST keep the answers already given.

#### Scenario: New description
- **WHEN** the user has answered three songs and changes the description
- **THEN** other songs are listed, and the three answers are kept

#### Scenario: Answer with a key
- **WHEN** the third song is selected and the user presses 2
- **THEN** it is answered Partly and the fourth song is selected

## ADDED Requirements

### Requirement: A tag's songs
Opening a tag MUST list its songs and its unrated suggestions, least sure first, each answerable with Yes, Partly or No in the list, and MUST say how many songs it has and how well it is known.

#### Scenario: Correct a song
- **WHEN** the user opens FLOWING and answers No for a suggested song
- **THEN** the song is not FLOWING and its row shows No

### Requirement: Rename and delete a tag
The user MUST be able to rename a tag to a name that is not empty and not another tag, and to delete a tag after confirming. Both MUST update the genre field of the songs' files.

#### Scenario: Rename
- **WHEN** the user renames STACATO to STACCATO
- **THEN** every song that was STACATO is STACCATO, in curria and in its genre field

#### Scenario: Delete
- **WHEN** the user deletes CHAOS and confirms
- **THEN** no song has CHAOS and it is removed from their genre fields
