# sounds-screen Specification

## Purpose

The pages for sound tags: describe a sound or start from a suggestion, set by listening which songs have it, and browse, adjust and remove the sound tags made.

## Requirements

### Requirement: Describe a sound
The page for a new sound tag MUST have a box to describe a sound in the user's words. Accepting the phrase MUST list songs from most to least alike, without tagging any. When no song has been listened to yet, the page MUST say so.

#### Scenario: A phrase
- **WHEN** the user types "singing bowls" and presses Return
- **THEN** songs are listed, most alike first, with a line among them, and no song is tagged

#### Scenario: Nothing heard yet
- **WHEN** curria has not listened to any song
- **THEN** the page says that sounds can be found once it has

### Requirement: Start from a suggestion
The page for a new sound tag MUST list the suggested sounds the user has not saved, each with the titles of the songs closest to it. Choosing one MUST list its songs with the line where the suggestion sets it.

#### Scenario: Pick one
- **WHEN** the user chooses "piano house"
- **THEN** its songs are listed with a line among them, and nothing is tagged

#### Scenario: Already saved
- **WHEN** the user has saved "piano house"
- **THEN** it is no longer listed among the suggestions

### Requirement: Move the line
While making or adjusting a sound tag, the list MUST show every song listened to, hidden ones left out, with the line among them. The user MUST be able to drag the line in the list, which MUST scroll when the line nears its edge, and to move it one song at a time with ↑ and ↓. Songs that would not have the sound MUST look quieter. The number of songs that would have it MUST follow the line.

#### Scenario: Drag
- **WHEN** 50 songs are above the line and the user drags it three songs up
- **THEN** 47 songs are above it and the button says 47 songs

#### Scenario: Drag to the edge
- **WHEN** the user holds the line at the bottom edge of the list
- **THEN** the list keeps scrolling and the line keeps moving down

#### Scenario: By key
- **WHEN** the line is selected and the user presses ↓
- **THEN** one more song is above it

### Requirement: See how alike the songs are
Above the list, a graph MUST show how the likeness falls from the closest song on, with the songs above the line marked. Dragging along it MUST move the line, and the list MUST scroll to show the line.

#### Scenario: A large move
- **WHEN** the user drags along the graph from the 50th song to the 7th
- **THEN** the line stands below the 7th song and is in view in the list

### Requirement: Judge by listening
While making or adjusting a sound tag, each song MUST be playable and show its intensity shape, likeness and length. Choosing a place in its shape MUST play the song from there. The list MUST NOT offer Yes and No.

#### Scenario: From the busy part
- **WHEN** the user clicks two thirds along a song's shape
- **THEN** that song plays from there and the line does not move

### Requirement: Save a sound tag
A new sound tag's page MUST have a button that says how many songs it will tag. Saving MUST open the tag's Songs. Leaving without saving MUST NOT tag any song.

#### Scenario: Save
- **WHEN** 12 songs are above the line and the user presses "Tag 12 songs"
- **THEN** those songs have the sound tag, it is in the sidebar with 12 beside it, and its Songs are open

### Requirement: Adjust a sound tag
A saved sound tag MUST have an Adjust button that shows the line, starting where it stands. While the line is moved, the page MUST say how many songs would be added or would lose the tag. Nothing MUST change until the user keeps it. Cancel MUST put the line back.

#### Scenario: Keep
- **WHEN** the user moves the line of a tag with 12 songs down by two and keeps it
- **THEN** the page said that 2 songs would be added, and the tag now has 14

#### Scenario: Cancel
- **WHEN** the user moves the line and presses Cancel
- **THEN** the same songs have the tag as before, and its Songs are open

### Requirement: Remove a sound tag
A saved sound tag's page MUST let the user remove the tag.

#### Scenario: Remove
- **WHEN** the user removes "singing bowls"
- **THEN** no song has it and it is no longer in the sidebar

### Requirement: The heading stays in view
While the songs of a sound tag scroll, its name, its buttons, its tabs or graph, and the column headings MUST stay in view. In the smallest window, 960×600, at least six songs MUST show below them.

#### Scenario: Scrolled
- **WHEN** the user scrolls down the list while adjusting
- **THEN** the button with the number of songs and the graph are still shown

### Requirement: Browse a sound tag's songs
Opening a saved sound tag MUST show two tabs, Songs and Suggestions, each with its number of songs, with Songs open first. Songs MUST list the songs that have it, most alike first, in the same columns as a personal tag's songs and beside the song details panel, where the sound tag can be taken off a song. Songs MUST NOT show likeness, a switch or the line.

#### Scenario: Browse
- **WHEN** the user opens "tribal drums" from the sidebar
- **THEN** its songs are listed as a personal tag's are, and playing one goes on through that list

#### Scenario: Take one off
- **WHEN** the user selects a song in "tribal drums" and takes the tag off it in the details panel
- **THEN** the song leaves the list, the number in Songs falls by one, and the panel offers to add the tag again

#### Scenario: A near miss answered No
- **WHEN** the user answers No for a suggested song that is not alike enough to have "piano"
- **THEN** the song is not listed in Songs

### Requirement: Songs that just miss a sound tag
A saved sound tag's Suggestions MUST list up to 20 songs whose likeness is below its threshold and that the user has not switched for it, most alike first, each playable and with its likeness. Copies of one song MUST be listed once, and not at all when the user has switched any of them. When there are none, the tab MUST say so.

#### Scenario: Near misses
- **WHEN** "piano" has a threshold of 36% and the user opens its Suggestions
- **THEN** the 20 songs closest below 36% are listed, the closest first

#### Scenario: Copies
- **WHEN** two copies of one song just miss "piano"
- **THEN** one row is listed

### Requirement: Answer a sound tag's suggestions
Each suggestion MUST be answerable Yes or No in the list. Yes MUST switch the sound tag on for that song and No MUST switch it off, for that song only. Taking an answer back MUST leave the song as it was before. The tab MUST say that an answer changes only that song.

#### Scenario: Yes
- **WHEN** the user answers Yes for Love Song in the Suggestions of "piano"
- **THEN** Love Song has "piano", and the number in Songs rises by one

#### Scenario: No
- **WHEN** the user answers No for Love Song and opens the tab again
- **THEN** Love Song is not listed

#### Scenario: Taken back
- **WHEN** the user answers Yes for Love Song and takes it back
- **THEN** Love Song does not have "piano" and follows its likeness again

### Requirement: Answer sound suggestions from the keyboard
In a sound tag's Suggestions, 1 MUST answer Yes and 3 No for the selected song, then select the next unanswered song below it and play it from a third of the way in. 2 MUST do nothing. S MUST skip the selected song, Backspace MUST clear its answer, and Z and an Undo button MUST take back the latest answer or clear, as in a personal tag's Suggestions. These keys MUST NOT act while the user is typing.

#### Scenario: No by key
- **WHEN** the third suggestion is selected and the user presses 3
- **THEN** it is answered No, and the fourth is selected and playing

#### Scenario: No Partly
- **WHEN** the user presses 2
- **THEN** nothing is answered and the selection stays

#### Scenario: Undo a slip
- **WHEN** the user presses 1 for Love Song and then Z
- **THEN** Love Song has no answer, follows its likeness again and is selected

#### Scenario: Skip
- **WHEN** the third suggestion is selected and the user presses S
- **THEN** it has no answer, and the fourth is selected and playing

### Requirement: Sound suggestions show their keys
While a sound tag's Suggestions lists songs, it MUST show above them the keys for Yes, No, Skip, Clear and Undo, and the selected song's answer buttons MUST show their keys. Partly MUST NOT be shown.

#### Scenario: Keys shown
- **WHEN** the user opens the Suggestions of "piano"
- **THEN** 1 Yes, 3 No, S Skip, Backspace Clear and Z Undo are shown above the songs

### Requirement: Sound suggestions stay put
While a sound tag's Suggestions is open, its songs MUST keep their order and place, with each answered song showing its answer, which the user can change. Opening the tab again MUST list the songs that just miss it now.

#### Scenario: Answered song
- **WHEN** the user answers Yes for the second suggestion
- **THEN** it stays second, marked Yes
