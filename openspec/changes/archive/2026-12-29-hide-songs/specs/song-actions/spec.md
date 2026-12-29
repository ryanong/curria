# Spec Delta

## MODIFIED Requirements

### Requirement: A song's menu
Right-clicking a song in the Library, on a tag's screen, in a set or beside one MUST open a menu for that song with Copy, Add personal tag, Add sound tag, Add to set and, last, Hide song, or Show again when it is hidden. ⇧F10 MUST open it for the selected song, and the whole menu MUST work from the keyboard. Opening it MUST NOT change the selection.

#### Scenario: Right-click
- **WHEN** Ke Ahi is selected and the user right-clicks Love Song
- **THEN** the menu acts on Love Song, and Ke Ahi stays selected

#### Scenario: Without the mouse
- **WHEN** the user presses ⇧F10 with Love Song selected, chooses Add to set, types "fri" and presses Return
- **THEN** Love Song is added to Friday

#### Scenario: A hidden song in a set
- **WHEN** the user right-clicks a hidden song in a set and chooses Show again
- **THEN** the song is no longer hidden or marked so
