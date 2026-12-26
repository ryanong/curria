# Spec Delta

## MODIFIED Requirements

### Requirement: Keys open each area

⌘1 MUST open Library, ⌘2 New songs, ⌘3 Personal tags, ⌘4 Sound tags and ⌘5 Sources. ⌘F MUST focus the search field, opening the Library when the current area has none. ⌘K MUST put the cursor in the sidebar's find box. ⌘N MUST create a new set, ⇧⌘N MUST start a new tag and ⌘R MUST update the library.

#### Scenario: Jump to Sources
- **WHEN** the user presses ⌘5 while typing in a field on the Tags screen
- **THEN** the Sources screen opens

#### Scenario: Find a set
- **WHEN** the user presses ⌘K on any screen
- **THEN** typing goes to the sidebar's find box, and the screen beside it does not change
