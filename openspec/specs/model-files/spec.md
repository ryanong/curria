# model-files Specification

## Purpose

Defines how Curria gets the model files it needs: they are downloaded on first use from pinned public sources and verified, and no weights ship inside the app.

## Requirements

### Requirement: Model files are pinned and verified
Each model file MUST be downloaded from a fixed repository revision. Its SHA-256 MUST be checked before it is used. A file that fails the check MUST NOT be kept.

#### Scenario: Corrupt download
- **WHEN** a downloaded model file's SHA-256 does not match the expected value
- **THEN** the file is discarded and the download is reported as failed

### Requirement: No model weights ship in the app
The app bundle and the disk image MUST NOT contain model weights.

#### Scenario: Inspect the bundle
- **WHEN** the released app bundle is listed
- **THEN** it contains no `.onnx` files

### Requirement: The app shows model downloads
When model files are missing, the app MUST show which files are downloading and how far along each is. After a failure, it MUST show the error and offer a retry.

#### Scenario: Download in progress
- **WHEN** the app starts with model files missing
- **THEN** it shows download progress until the files are ready

#### Scenario: Offline
- **WHEN** a model download fails because there is no network
- **THEN** the app shows the error with a retry action, and the rest of the library stays usable

### Requirement: Model sources and licences are credited
The README MUST list each model with its source, the pinned revision and its licence. A model repository hosted for Curria MUST carry a model card that credits the original authors, states their licence and says what was changed.

#### Scenario: README credits
- **WHEN** the README is read
- **THEN** it names MuQ-MuLan with its licence and link

### Requirement: Downloaded models can be deleted
The user MUST be able to delete the downloaded model files after confirming. Only Curria's own model files MUST be deleted, never other files in a shared cache. Deleting MUST NOT start while a model download or training runs. Deleted files MUST be downloaded again the next time they are needed.

#### Scenario: Delete models
- **WHEN** the user deletes the models and confirms
- **THEN** the model files are gone, and the next update downloads them again

#### Scenario: Training running
- **WHEN** training is running and the user chooses Delete models
- **THEN** the app says to wait for it to finish, and nothing is deleted

### Requirement: The listening model downloads on first use
The listening model's files MUST be downloaded on first use and stored in the Hugging Face cache. The user MUST NOT need to run an export script.

#### Scenario: First update without the files
- **WHEN** the model files are not on the machine and an update needs them
- **THEN** they are downloaded, verified and used

#### Scenario: Files already cached
- **WHEN** the model files are already in the cache
- **THEN** nothing is downloaded
