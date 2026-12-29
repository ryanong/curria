# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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

## REMOVED Requirements

### Requirement: The selected tag's panel
**Reason**: The panel repeated the list beside it, and choosing a tag did not open it.
**Migration**: Its contents are on the tag's own page; see "A tag's details on its page".
