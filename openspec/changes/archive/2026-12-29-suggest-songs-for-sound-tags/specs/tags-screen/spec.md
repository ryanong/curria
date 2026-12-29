# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
