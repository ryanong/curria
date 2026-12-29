# tags-screen Specification

## Purpose

The Tags screen: create a tag in your own words, teach it to curria with songs, and see in plain language how well curria knows it.

## Requirements

### Requirement: See how well each tag is known
The screen MUST list every tag on one line, with its colour, the number of songs the user has given it, one of "just started", "still learning" or "reliable" with a short reason, and its next useful step. Tags that are not reliable MUST come first. All of this MUST show in the smallest window. When the evidence says more examples are not expected to help, the tag's page MUST say so.

#### Scenario: Reliable tag
- **WHEN** STACATO passed its last readiness check with 86% recall and 86% precision
- **THEN** it is shown as reliable, with the 86% of the user's songs it found

#### Scenario: Too few songs
- **WHEN** a tag has fewer songs than the readiness bar needs
- **THEN** it is shown as just started, with the number needed, and no accuracy is claimed

#### Scenario: More songs will not help
- **WHEN** a tag is not ready and its learning curve has plateaued
- **THEN** the tag's page says more songs are not expected to help

#### Scenario: Smallest window
- **WHEN** the user opens the screen at 960×600 with four tags
- **THEN** all four are in sight, each with its songs, status and next step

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
Opening a tag MUST show two tabs, Songs and Suggestions, each with its number of songs, and MUST say how well the tag is known. Songs MUST be open first and MUST list only the songs answered Yes or Partly, including those given by a playlist or a genre. Suggestions and songs answered No MUST NOT be listed in Songs. The number beside the tag in the sidebar MUST be the number in Songs.

#### Scenario: Open a tag
- **WHEN** FLOWING has 553 songs answered Yes, 1 answered No and 149 suggestions, and the user opens it
- **THEN** Songs is open with 553 songs, and the sidebar shows 553

#### Scenario: Partly
- **WHEN** a song is partly FLOWING
- **THEN** it is listed in Songs, marked Partly

#### Scenario: Correct a song
- **WHEN** the user opens FLOWING's Suggestions and answers No for a song
- **THEN** the song is not FLOWING and its row shows No

### Requirement: Rename and delete a tag
The user MUST be able to rename a tag to a name that is not empty and not another tag, and to delete a tag after confirming. Both MUST update the genre field of the songs' files. A tag's right-click menu in the sidebar MUST offer Rename and Delete tag, which open the tag ready to be renamed, or asking to confirm.

#### Scenario: Rename
- **WHEN** the user renames STACATO to STACCATO
- **THEN** every song that was STACATO is STACCATO, in curria and in its genre field

#### Scenario: Delete
- **WHEN** the user deletes CHAOS and confirms
- **THEN** no song has CHAOS and it is removed from their genre fields

#### Scenario: Delete from the sidebar
- **WHEN** the user right-clicks CHAOS in the sidebar and chooses Delete tag
- **THEN** CHAOS opens and asks to confirm, and nothing is deleted until the user does

### Requirement: See and restore ignored genres
The Tags screen MUST list the ignored genre tokens with the number of songs carrying each, folded away until the user opens them. The user MUST be able to un-ignore a token, which offers it again for review.

#### Scenario: Un-ignore
- **WHEN** the user un-ignores `Tribal`
- **THEN** `Tribal` leaves the ignored list and is offered for review as a new tag

### Requirement: A tag's suggestions
The Suggestions tab MUST list the songs curria suggests for the tag that the user has not answered, least sure first, each playable and answerable with Yes, Partly or No in the list. Copies of one song MUST be listed once, and not at all when the user has answered any of them for the tag.

#### Scenario: Least sure first
- **WHEN** curria is 52% sure of Vernal and 90% sure of Muladhara for FLOWING
- **THEN** Vernal is listed above Muladhara

#### Scenario: Copies
- **WHEN** two copies of one song are suggested
- **THEN** one row is listed

### Requirement: Closest songs when there are no suggestions
When curria suggests no songs for a tag, the Suggestions tab MUST list up to 20 unanswered songs that sound most like the tag's Yes songs, most alike first, and MUST say that curria cannot guess the tag yet. When there are no such songs, it MUST say what to do next.

#### Scenario: New tag
- **WHEN** a tag has three Yes songs and no suggestions
- **THEN** the 20 closest songs are listed, and the tab says curria cannot guess this tag yet

#### Scenario: Nothing to compare with
- **WHEN** a tag has no Yes songs curria has listened to
- **THEN** no songs are listed, and the tab says to answer Yes to some songs first

### Requirement: Answer suggestions from the keyboard
In Suggestions, keys 1, 2 and 3 MUST answer Yes, Partly and No for the selected song, then select the next unanswered song below it and play it from a third of the way in. Backspace MUST clear the selected song's answer and keep it selected. These keys MUST NOT act while the user is typing. Answering with a click MUST NOT change what is selected or playing.

#### Scenario: Partly by key
- **WHEN** the third suggestion is selected and the user presses 2
- **THEN** it is answered Partly, and the fourth is selected and playing

#### Scenario: Last song
- **WHEN** the user answers the last song by key
- **THEN** it stays selected and no other song starts

#### Scenario: Wrong key
- **WHEN** the user goes back to an answered song and presses Backspace
- **THEN** its answer is withdrawn, it stays selected and the other answers are kept

#### Scenario: Nothing to clear
- **WHEN** the selected song has no answer and the user presses Backspace
- **THEN** nothing changes

### Requirement: Skip a suggestion
In Suggestions, S MUST leave the selected song as it is, then select the next unanswered song below it and play it from a third of the way in. Skipping MUST NOT save anything. S MUST NOT act while the user is typing.

#### Scenario: Not sure
- **WHEN** the third suggestion is selected and the user presses S
- **THEN** it has no answer, and the fourth is selected and playing

#### Scenario: Skipped songs come back
- **WHEN** the user skips a song and opens the tab again
- **THEN** the song is still suggested

### Requirement: Undo answers in Suggestions
In Suggestions, Z and an Undo button MUST take back the latest answer or clear made there, by key or click, put the song back as it was before it, and select that song without changing what plays. Each further Undo MUST take back the one before. Leaving the tab MUST end what can be undone. Z MUST NOT act while the user is typing.

#### Scenario: A slip
- **WHEN** the user presses 3 for Vernal, which selects Muladhara, and then presses Z
- **THEN** Vernal has no answer and is selected

#### Scenario: Two steps
- **WHEN** the user answers Vernal, then Muladhara, and presses Z twice
- **THEN** neither has an answer, and Vernal is selected

#### Scenario: A changed answer
- **WHEN** the user answers Yes for Vernal, changes it to No and presses Z
- **THEN** Vernal is answered Yes

#### Scenario: A cleared answer
- **WHEN** the user clears Vernal's Yes with Backspace and presses Z
- **THEN** Vernal is answered Yes

#### Scenario: Nothing to undo
- **WHEN** the user opens Suggestions and has answered nothing there
- **THEN** Undo is disabled and Z does nothing

### Requirement: Suggestions show their keys
While Suggestions lists songs, it MUST show above them the keys for Yes, Partly, No, Skip, Clear and Undo, including when curria cannot guess the tag yet. The selected song's answer buttons MUST show their keys.

#### Scenario: New tag
- **WHEN** curria cannot guess a tag yet and lists the closest songs
- **THEN** the keys are shown above them

#### Scenario: Selected song
- **WHEN** the user selects the second suggestion
- **THEN** its buttons show 1, 2 and 3, and no other song's buttons show keys

### Requirement: Suggestions stay put
While the Suggestions tab is open, its songs MUST keep their order and place, including songs answered there and when a background update changes the guesses. Each answered song MUST show its answer, which the user can change. A Yes or Partly MUST appear in Songs at once. Opening the tab again MUST list the current suggestions, without answered songs.

#### Scenario: Answered song
- **WHEN** the user answers Yes for the second suggestion
- **THEN** it stays second, marked Yes, and the number in Songs rises by one

#### Scenario: Come back later
- **WHEN** the user answers a song, opens Songs and returns to Suggestions
- **THEN** the answered song is no longer listed there

### Requirement: Next step opens Suggestions
When a tag's next useful step is to answer songs or listen to new finds, choosing it MUST open that tag with Suggestions showing.

#### Scenario: Answer songs
- **WHEN** LYRICAL's next step is to answer songs and the user chooses it
- **THEN** LYRICAL opens on Suggestions

### Requirement: Start a tag from anywhere
The + beside Personal tags in the sidebar MUST open the first step of creating a tag, with nothing filled in, as Create a tag and the menu bar do, whichever screen is open. Answers given for a tag still being taught MUST be saved first.

#### Scenario: From another screen
- **WHEN** a set is open and the user presses the + beside Personal tags
- **THEN** the first step of creating a tag is shown

#### Scenario: From the tags page
- **WHEN** the tags page is open and the user presses the +
- **THEN** the first step of creating a tag is shown

#### Scenario: While teaching a tag
- **WHEN** the user has answered two songs Yes for the new tag SUNRISE and presses the +
- **THEN** SUNRISE exists with those two songs, and the first step of creating a tag is shown with nothing filled in

#### Scenario: While teaching a tag with no answers
- **WHEN** the user has named a tag, answered no song and presses the +
- **THEN** no tag is created, and the first step of creating a tag is shown with nothing filled in

### Requirement: Answers that cannot be saved stay
When the user starts another tag and the answers of the tag being taught cannot be saved, that tag MUST stay open with its answers, and the app MUST say why.

#### Scenario: The name was taken
- **WHEN** the user has answered songs for the new tag SUNRISE, another tag called SUNRISE has been made since, and the user presses the +
- **THEN** the tag being taught stays open at its name, saying there is already a tag called SUNRISE, with its answers kept

#### Scenario: Saving fails
- **WHEN** saving the answers fails after the user presses the +
- **THEN** the tag being taught stays open with its answers, and the error is shown

### Requirement: Open a tag from the overview
Choosing a tag's line on the Tags screen MUST open that tag, as choosing it in the sidebar does. Choosing its next step MUST take that step instead.

#### Scenario: Open
- **WHEN** the user clicks FLOWING's line
- **THEN** FLOWING opens on its songs

#### Scenario: Next step
- **WHEN** LYRICAL's next step is to answer songs and the user chooses it
- **THEN** LYRICAL opens on Suggestions

### Requirement: A tag's details on its page
A personal tag's page MUST show, above its tabs, how well the tag is known, how many songs were answered Yes, Partly and No, the test results behind it in plain language, and the playlist that teaches it if there is one, with a way to manage it.

#### Scenario: Taught by a playlist
- **WHEN** the user opens FLOWING, which the Apple Music playlist "Flowing" teaches
- **THEN** its page names that playlist and offers to manage it

#### Scenario: Test results
- **WHEN** STACATO passed its last readiness check with 86% recall and 92% precision and the user opens it
- **THEN** its page says it found 86% of the user's STACATO songs and that 92% of its picks were right
