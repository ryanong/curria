# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
In Suggestions, keys 1, 2 and 3 MUST answer Yes, Partly and No for the selected song, then select the next unanswered song below it and play it from a third of the way in. Z MUST clear the selected song's answer. These keys MUST NOT act while the user is typing. Answering with a click MUST NOT change what is selected or playing.

#### Scenario: Partly by key
- **WHEN** the third suggestion is selected and the user presses 2
- **THEN** it is answered Partly, and the fourth is selected and playing

#### Scenario: Last song
- **WHEN** the user answers the last song by key
- **THEN** it stays selected and no other song starts

#### Scenario: Wrong key
- **WHEN** the user goes back to an answered song and presses Z
- **THEN** its answer is withdrawn and the other answers are kept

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
