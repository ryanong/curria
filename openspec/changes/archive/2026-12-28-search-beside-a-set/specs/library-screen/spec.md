# Spec Delta

## MODIFIED Requirements

### Requirement: Choose what a search shows
The search box MUST offer All, Name and Feel, with the number of name matches on Name and of sound results on Feel. Beside a set it MUST offer them only while there is a search. Choosing one MUST change only what is shown, not run the search again. The choice MUST be All each time the app opens.

#### Scenario: Name only
- **WHEN** the user searches "sunday drums" and chooses Name
- **THEN** only name matches are listed

#### Scenario: Back to All
- **WHEN** the user chose Feel and reopens the app
- **THEN** All is chosen

#### Scenario: Beside a set
- **WHEN** a set is open and the search is empty
- **THEN** All, Name and Feel are not shown until the user types
