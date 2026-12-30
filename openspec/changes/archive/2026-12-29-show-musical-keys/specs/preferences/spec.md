# Spec Delta

## ADDED Requirements

### Requirement: The choice of song keys is kept
How song keys are shown MUST be kept when the app is reopened. It MUST be Camelot until the user changes it.

#### Scenario: Reopen
- **WHEN** the user chooses Both and reopens the app
- **THEN** Both is still chosen

#### Scenario: First use
- **WHEN** the user has never chosen how song keys are shown
- **THEN** they are shown as Camelot codes
