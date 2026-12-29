# sounds-screen Specification

## Purpose

The Sounds screen: find a sound in curria's vocabulary, see which songs have it, and tag them all at once.

## Requirements

### Requirement: Starter vocabulary when empty
With the search empty, the screen MUST show the vocabulary in its groups.

#### Scenario: Open the screen
- **WHEN** the user opens Sounds
- **THEN** terms are shown under groups such as Instruments, Vocals and Texture

### Requirement: Typing filters terms
Typing MUST filter the vocabulary terms, not songs, and MUST NOT offer the typed text as a term. Each listed term MUST show how many songs would have it.

#### Scenario: Type trib
- **WHEN** the user types `trib`
- **THEN** only terms containing it, such as "tribal drums", are listed, each with its song count

### Requirement: Preview a term
Picking a term MUST list its songs from most to least alike, playable, and the number listed MUST equal its song count.

#### Scenario: Pick a term
- **WHEN** the user picks "female vocal" showing 87 songs
- **THEN** 87 songs are listed, most alike first

### Requirement: Save and remove
The user MUST be able to save a previewed term as a sound tag and remove a saved one. Saved terms MUST be marked in the list.

#### Scenario: Save
- **WHEN** the user saves "female vocal"
- **THEN** it is marked saved and its songs have the sound tag

### Requirement: A sound tag's songs
Opening a saved sound tag MUST show two tabs, Songs and Suggestions, each with its number of songs, with Songs open first. Songs MUST list its songs, most alike first, each with its likeness and a switch that turns the sound tag off or on for that song, beside the song details panel. It MUST also list songs switched off that are alike enough to have it, but not count them.

#### Scenario: Switch off from the list
- **WHEN** the user opens "tribal drums" and switches it off for one song
- **THEN** that song's switch shows off, and the song no longer has the sound tag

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

### Requirement: Saved terms first
With the search empty, the user's saved sound tags MUST be listed in their own group above the vocabulary groups.

#### Scenario: Two saved
- **WHEN** the user has saved "tribal drums" and "female vocal" and opens Find a sound
- **THEN** both are listed first, marked saved

### Requirement: Say which sounds are listed
Finding a sound MUST say that only sounds curria has learned to recognise are listed.

#### Scenario: Searching for an unknown sound
- **WHEN** the user searches for a sound curria cannot recognise
- **THEN** no sound is listed, and the note says only recognised sounds are listed
