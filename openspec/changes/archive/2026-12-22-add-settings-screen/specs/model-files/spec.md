# Spec Delta

## ADDED Requirements

### Requirement: Downloaded models can be deleted
The user MUST be able to delete the downloaded model files after confirming. Only Curria's own model files MUST be deleted, never other files in a shared cache. Deleting MUST NOT start while a model download or training runs. Deleted files MUST be downloaded again the next time they are needed.

#### Scenario: Delete models
- **WHEN** the user deletes the models and confirms
- **THEN** the model files are gone, and the next update downloads them again

#### Scenario: Training running
- **WHEN** training is running and the user chooses Delete models
- **THEN** the app says to wait for it to finish, and nothing is deleted
