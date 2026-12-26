# Spec Delta

## ADDED Requirements

### Requirement: Why a search found the song
While a search is shown in the Library, the panel MUST give the full reason a selected sound result was found, below the genre field. It MUST NOT show a reason for a song that is only a name match, or once the search is cleared.

#### Scenario: A sound result
- **WHEN** the user selects a sound result found as "58% like it · no pulse"
- **THEN** the panel shows that reason in full below the genre field

#### Scenario: Search cleared
- **WHEN** the user clears the search with that song still selected
- **THEN** the reason is gone and the rest of the panel is unchanged
