# Spec Delta

## MODIFIED Requirements

### Requirement: The sound output can be chosen
Settings and the player bar MUST list the available sound outputs and System default. The choice MUST be the same in both and MUST be kept when the app is reopened.

#### Scenario: Choose an interface
- **WHEN** the user chooses "Scarlett 2i2" and reopens the app
- **THEN** "Scarlett 2i2" is still chosen

## ADDED Requirements

### Requirement: The volume is kept
The volume MUST be kept when the app is reopened. It MUST be full until the user changes it.

#### Scenario: Reopen
- **WHEN** the user sets the volume to half and reopens the app
- **THEN** the volume is at half

#### Scenario: First use
- **WHEN** the user has never changed the volume
- **THEN** it is full
