# new-songs-screen Specification

## Purpose

A queue of songs the user has not rated yet, with curria's suggested tags filled in, so that confirming a good guess takes one key press.

## Requirements

### Requirement: Queue of unrated songs
The screen MUST offer every song that has no rating for any tag, most recently added first, and MUST show how many are waiting, also in the navigation. A song MUST stop waiting when it is confirmed here or rated anywhere else.

#### Scenario: Songs added
- **WHEN** 20 songs are added to the library
- **THEN** the number waiting rises by 20, and they come first

#### Scenario: Rated elsewhere
- **WHEN** the user answers a question about a waiting song in the Library player
- **THEN** the song is no longer waiting

### Requirement: The list stays put
The songs MUST stay in the same order in the list while the app runs, whichever one is open. The open song MUST be marked in its place. A song that is confirmed, skipped or rated elsewhere MUST stay in its place, marked as such, until the app restarts. Songs added meanwhile come first.

#### Scenario: Another song opened
- **WHEN** the user opens the fifth song in the list
- **THEN** every song is at the same place as before, and the fifth is marked as open

#### Scenario: Song confirmed
- **WHEN** the user confirms a song
- **THEN** it stays in its place, marked as confirmed, and the number waiting falls by one

#### Scenario: App restarted
- **WHEN** the user restarts the app after confirming a song and skipping another
- **THEN** the confirmed song is gone from the list and the skipped one is waiting again

### Requirement: Return to any song
The user MUST be able to go to any song in the list, by the up and down arrow keys or by clicking it, also after the last one. Going to a confirmed song MUST keep its answers. The user MUST be able to change and confirm them again, or to clear them, which withdraws the ratings and leaves the song open. Space MUST play or pause, and the left and right arrow keys MUST jump 10 seconds.

#### Scenario: Earlier answer cleared
- **WHEN** the user goes back to a song confirmed several songs ago and clears its answer
- **THEN** its ratings are withdrawn, the same song stays open, and the other songs keep theirs

#### Scenario: Confirmed again
- **WHEN** the user changes a tag on a confirmed song and confirms it
- **THEN** the new answers replace the earlier ones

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
Confirming MUST save the state of every tag shown as the user's rating, together, and open the next song without an answer: those further on first, then those left behind. The app MUST say what will be saved. The user MUST be able to undo the last confirmation, and to skip a song without rating it. Skipped songs MUST NOT come up again by themselves. A waiting song that has suggestions MUST be confirmable from the list without opening it.

#### Scenario: Confirm with Enter
- **WHEN** STACATO is yes, FLOWING is partly, the other tags are no, and the user presses Enter
- **THEN** those ratings are saved, including the no answers, and the next song opens

#### Scenario: Undo
- **WHEN** the user undoes a confirmation
- **THEN** its ratings are withdrawn and the song is waiting again

#### Scenario: Skip
- **WHEN** the user skips a song
- **THEN** it stays unrated and the next song opens

#### Scenario: No suggestions
- **WHEN** a waiting song has no suggestions
- **THEN** it cannot be confirmed from the list

### Requirement: How many are left to confirm
The header MUST say how many new songs are still to confirm, how many of all of them are confirmed, and which library they came from and when.

#### Scenario: Partly confirmed
- **WHEN** 3 of 12 new songs from Apple Music are confirmed
- **THEN** the header reads "9 to confirm" with "3 of 12 confirmed · added from Apple Music" and when

### Requirement: Confirm all guesses
The user MUST be able to confirm every new song's filled-in tags at once. It MUST count as the user confirming each song, and MUST NOT touch songs they skipped or changed.

#### Scenario: Confirm all
- **WHEN** 9 songs are left, and the user changed one of them
- **THEN** the other 8 are confirmed as filled in, and the changed one is confirmed with the user's change
