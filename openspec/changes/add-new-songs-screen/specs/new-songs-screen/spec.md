## Purpose

A queue of songs the user has not rated yet, with curria's suggested tags filled in, so that confirming a good guess takes one key press.

## ADDED Requirements

### Requirement: Queue of unrated songs
The screen MUST offer every song that has no rating for any tag, most recently added first, and MUST show how many are waiting, also in the navigation. A song MUST leave the queue when it is confirmed here or rated anywhere else.

#### Scenario: Songs added
- **WHEN** 20 songs are added to the library
- **THEN** the number waiting rises by 20, and they come first

#### Scenario: Rated elsewhere
- **WHEN** the user answers a question about a waiting song in the Library player
- **THEN** the song is no longer waiting

### Requirement: Suggestions are filled in, not saved
The suggested tags of a song MUST be filled in: yes for a tag curria is ready for, partly for one it is not. They MUST NOT count as ratings until the user confirms. What is filled in for the open song MUST NOT change unless the user changes it.

#### Scenario: Song not confirmed
- **WHEN** the user looks at a song with STACATO filled in and leaves without confirming
- **THEN** the song has no STACATO rating

#### Scenario: Update while listening
- **WHEN** a background update changes the suggestions while a song is open
- **THEN** the open song's tags stay as they were

### Requirement: Change a tag with one key
Pressing a tag, or its key, MUST move it from no to yes, from yes to partly, and from partly to no. The first 15 tags, in the order they were created, MUST have the five left-hand letter keys of the top, middle and bottom rows, by position on the keyboard, labelled with the letters of the user's layout. Further tags MUST still work by pressing them. Tag keys MUST NOT act while the user is typing.

#### Scenario: Press again
- **WHEN** STACATO is filled in as yes and the user presses its key twice
- **THEN** it is partly after the first press and no after the second

#### Scenario: Seventh tag
- **WHEN** the user has seven tags on a QWERTY keyboard
- **THEN** the seventh has the key S

#### Scenario: French keyboard
- **WHEN** the layout is AZERTY
- **THEN** the first two tags are labelled A and Z, and those keys change them

### Requirement: Confirm a song
Confirming MUST save the state of every tag shown as the user's rating, together, and open the next song. The app MUST say what will be saved. The user MUST be able to undo the last confirmation, and to move a song to the back of the queue instead. A waiting song that has suggestions MUST be confirmable from the list without opening it.

#### Scenario: Confirm with Enter
- **WHEN** STACATO is yes, FLOWING is partly, the other tags are no, and the user presses Enter
- **THEN** those ratings are saved, including the no answers, and the next song opens

#### Scenario: Undo
- **WHEN** the user undoes a confirmation
- **THEN** its ratings are withdrawn and the song is back in the queue

#### Scenario: No suggestions
- **WHEN** a waiting song has no suggestions
- **THEN** it cannot be confirmed from the list
