# Spec Delta

## MODIFIED Requirements

### Requirement: App-wide keys do not take screen keys

App-wide shortcuts MUST NOT use a bare letter or number key, so the tag and sound-tag keys on New songs and the answer keys in a tag's Suggestions keep working. ⌘ shortcuts MUST follow the letter the user's layout shows, not the key's position.

#### Scenario: Tag key still works
- **WHEN** the user presses a tag's number key on New songs
- **THEN** that tag's answer changes and no menu action runs

#### Scenario: Answer key still works
- **WHEN** the user presses 1 in a tag's Suggestions
- **THEN** the selected song is answered Yes and no menu action runs
