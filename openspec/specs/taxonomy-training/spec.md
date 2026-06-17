## ADDED Requirements

### Requirement: Label discovery from folder structure
The train command MUST discover label names from the subdirectory names of the provided labeled music directory. Each subdirectory name becomes a label. No hardcoded label names SHALL exist in the application.

#### Scenario: Folder-based label discovery
- **WHEN** `curria train /path/to/bucketed` is run and the directory contains subdirectories `flow/`, `staccato/`, `chaos/`
- **THEN** the labels `flow`, `staccato`, `chaos` are registered and tracks in each folder are assigned that label

### Requirement: CSV sidecar label support
The train command MUST also accept a CSV file mapping track paths to one or more labels, enabling multi-label assignments that folder structure cannot express.

#### Scenario: CSV label assignment
- **WHEN** `curria train --labels labels.csv` is run with a CSV of format `path, label1, label2, ...`
- **THEN** tracks are assigned all listed labels as a multi-label training set

### Requirement: Multi-label linear classifier training
The system MUST train a linear classifier head (512+N → num_labels, sigmoid activation) using binary cross-entropy loss over the stored CLAP embeddings of labeled tracks. Metadata features (BPM normalized, key one-hot) SHALL be optionally concatenated to the embedding when available.

#### Scenario: Successful training
- **WHEN** `curria train` is run with labeled tracks that all have stored embeddings
- **THEN** a linear classifier is trained and saved to the database, with per-label training accuracy reported

#### Scenario: Missing embeddings warning
- **WHEN** some labeled tracks do not yet have stored embeddings
- **THEN** the user is warned and prompted to run `curria ingest` first; training is aborted

### Requirement: Minimum examples warning
The system MUST warn the user if any label has fewer than 20 labeled examples, as classifier accuracy may be poor.

#### Scenario: Low example count warning
- **WHEN** a label has fewer than 20 training examples
- **THEN** a warning is printed: `Warning: label 'X' has only N examples. Consider labeling more tracks for better accuracy.`

### Requirement: Zero-shot baseline
Before training, the system MUST optionally compute zero-shot accuracy using CLAP's text encoder with the label names as prompts, providing a baseline to compare trained classifier performance against.

#### Scenario: Zero-shot baseline report
- **WHEN** `curria train --zero-shot-baseline` is run
- **THEN** zero-shot accuracy per label is printed before training begins

### Requirement: Model persistence
The trained classifier weights MUST be saved to the SQLite database and versioned with a timestamp. The most recent trained model SHALL be used by default for classification.

#### Scenario: Model saved after training
- **WHEN** training completes successfully
- **THEN** the model weights and label mapping are stored in the database with a training timestamp
