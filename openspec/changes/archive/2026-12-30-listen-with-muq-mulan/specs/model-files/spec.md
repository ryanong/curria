# Spec Delta

## ADDED Requirements

### Requirement: The listening model downloads on first use
The listening model's files MUST be downloaded on first use and stored in the Hugging Face cache. The user MUST NOT need to run an export script.

#### Scenario: First update without the files
- **WHEN** the model files are not on the machine and an update needs them
- **THEN** they are downloaded, verified and used

#### Scenario: Files already cached
- **WHEN** the model files are already in the cache
- **THEN** nothing is downloaded

## MODIFIED Requirements

### Requirement: Model sources and licences are credited
The README MUST list each model with its source, the pinned revision and its licence. A model repository hosted for Curria MUST carry a model card that credits the original authors, states their licence and says what was changed.

#### Scenario: README credits
- **WHEN** the README is read
- **THEN** it names MuQ-MuLan with its licence and link

## REMOVED Requirements

### Requirement: MuQ downloads like CLAP
**Reason**: Both models are replaced by one.
**Migration**: See The listening model downloads on first use.
