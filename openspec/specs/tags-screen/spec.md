# tags-screen Specification

## Purpose

The Tags screen: create a tag in your own words, teach it to curria with songs, and see in plain language how well curria knows it.

## Requirements

### Requirement: See how well each tag is known
The screen MUST list every tag with the number of songs the user has given it, one of "just started", "still learning" or "reliable", and the test results behind it in plain language. It MUST offer the next useful step. When the evidence says more examples are not expected to help, it MUST say so.

#### Scenario: Reliable tag
- **WHEN** STACATO passed its last readiness check with 86% recall and 86% precision
- **THEN** it is shown as reliable, with how many of the user's songs it found and how many of its picks were right

#### Scenario: Too few songs
- **WHEN** a tag has fewer songs than the readiness bar needs
- **THEN** it is shown as just started, with the number needed, and no accuracy is claimed

#### Scenario: More songs will not help
- **WHEN** a tag is not ready and its learning curve has plateaued
- **THEN** the screen says more songs are not expected to help

### Requirement: Create a tag by name
The user MUST be able to create a tag with any name that is not empty and not already a tag, ignoring capitals and surrounding spaces.

#### Scenario: Name already used
- **WHEN** the user enters `still` and a STILL tag exists
- **THEN** the app says the tag exists and does not continue

### Requirement: Teach by description
The user MUST be able to describe the tag in their own words and get the closest songs in the library as the main list, play each, and answer Yes, Partly or No in the list, changing or clearing an answer at any time. Keys 1, 2 and 3 MUST answer Yes, Partly and No for the selected song and select the next one. Changing the description MUST keep the answers already given.

#### Scenario: New description
- **WHEN** the user has answered three songs and changes the description
- **THEN** other songs are listed, and the three answers are kept

#### Scenario: Answer with a key
- **WHEN** the third song is selected and the user presses 2
- **THEN** it is answered Partly and the fourth song is selected

### Requirement: Teach from a playlist
The user MUST be able to choose a playlist from the home library to teach the tag. Its songs MUST count as Yes, and songs added to it later MUST be learned when the home is read again.

#### Scenario: Playlist chosen
- **WHEN** the user creates the tag from a playlist of 60 songs
- **THEN** the tag has those 60 songs, and the playlist is its training playlist

### Requirement: Progress while teaching
While the user teaches by description, the app MUST show how many songs they have answered Yes out of the number readiness needs. Partly and No MUST NOT fill it. It MUST be clear that the tag can be created before it is full, and that a full bar means curria can check itself, not that the tag is reliable.

#### Scenario: Mixed answers
- **WHEN** the user has answered 3 Yes, 1 Partly and 1 No, and 50 examples are needed
- **THEN** the progress is 3 of 50

### Requirement: Finish now or later
The user MUST be able to create the tag after at least one Yes or Partly. Leaving with Finish later MUST keep the answers. Leaving without any MUST create nothing.

#### Scenario: Finish later
- **WHEN** the user has answered two songs Yes and chooses Finish later
- **THEN** the tag exists with those two songs, and the Tags screen offers to keep teaching it

#### Scenario: No answers
- **WHEN** the user leaves before answering any song
- **THEN** no tag is created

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

### Requirement: See and restore ignored genres
The Tags screen MUST list the ignored genre tokens with the number of songs carrying each. The user MUST be able to un-ignore a token, which offers it again for review.

#### Scenario: Un-ignore
- **WHEN** the user un-ignores `Tribal`
- **THEN** `Tribal` leaves the ignored list and is offered for review as a new tag

### Requirement: The selected tag's panel
Selecting a tag MUST show beside the list its answers by Yes, Partly and No, the test behind how well it is known, the playlist that teaches it if there is one, the next useful step, and Rename and Delete tag.

#### Scenario: Taught by a playlist
- **WHEN** the user selects FLOWING, which the Apple Music playlist "Flowing" teaches
- **THEN** the panel names that playlist and offers to manage it
