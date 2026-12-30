# preferences Specification

## Purpose

Keeps the user's preferences in the config file beside the library, where the app reads and writes them, so they outlive the library itself.

## Requirements

### Requirement: Preferences are kept in the config file
Preferences MUST be saved to the config file, not the library. Changing one MUST keep the file's other values. Deleting or restoring the library MUST NOT change them.

#### Scenario: Restore keeps preferences
- **WHEN** the user has chosen an output and then restores a backup
- **THEN** the chosen output is still chosen

#### Scenario: Other values kept
- **WHEN** the config file sets min_examples to 40 and the user changes the sound output
- **THEN** min_examples is still 40

### Requirement: The readiness bar can be edited
Settings MUST show the readiness bar's four values: accuracy margin, minimum precision, minimum examples and separability floor. The user MUST be able to change each and reset each to its default. A change MUST apply to the next readiness measurement without restarting.

#### Scenario: Raise the minimum examples
- **WHEN** the user sets minimum examples to 60
- **THEN** the config file holds 60 and the next training measures readiness with it

#### Scenario: Reset to default
- **WHEN** the user resets minimum precision
- **THEN** the value is removed from the config file and the default applies

### Requirement: Invalid readiness values are refused
A value outside its range MUST be refused with a reason, and MUST NOT be saved. Percentages MUST be 0 to 100, separability 0 to 1, and minimum examples a whole number of at least 1.

#### Scenario: Separability above 1
- **WHEN** the user enters 1.5 as the separability floor
- **THEN** the app says it must be between 0 and 1, and the saved value is unchanged

### Requirement: The sound output can be chosen
Settings and the player bar MUST list the available sound outputs and System default. The choice MUST be the same in both and MUST be kept when the app is reopened.

#### Scenario: Choose an interface
- **WHEN** the user chooses "Scarlett 2i2" and reopens the app
- **THEN** "Scarlett 2i2" is still chosen

### Requirement: The volume is kept
The volume MUST be kept when the app is reopened. It MUST be full until the user changes it.

#### Scenario: Reopen
- **WHEN** the user sets the volume to half and reopens the app
- **THEN** the volume is at half

#### Scenario: First use
- **WHEN** the user has never changed the volume
- **THEN** it is full

### Requirement: The choice of song keys is kept
How song keys are shown MUST be kept when the app is reopened. It MUST be Camelot until the user changes it.

#### Scenario: Reopen
- **WHEN** the user chooses Both and reopens the app
- **THEN** Both is still chosen

#### Scenario: First use
- **WHEN** the user has never chosen how song keys are shown
- **THEN** they are shown as Camelot codes
