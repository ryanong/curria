## MODIFIED Requirements

### Requirement: Minimum examples warning
The system MUST report, for every label, whether it has enough examples to be usable, using the measured example count from that label's learning curve rather than a fixed constant. Where a label has not reached the readiness bar, the system MUST report whether the evidence indicates that more examples are expected to help, are not expected to help, or that the result is inconclusive.

#### Scenario: Low example count warning
- **WHEN** a label has fewer examples than the count its learning curve shows to be sufficient
- **THEN** a warning is printed naming the label, its current example count, and the measured count required

#### Scenario: More examples will not help
- **WHEN** a label has plateaued below the readiness bar
- **THEN** the warning states that additional examples of that label are not expected to help, and identifies the feature space rather than the example count as the limitation

#### Scenario: Sufficient examples
- **WHEN** a label has at least the measured sufficient count and meets the readiness bar
- **THEN** no warning is printed for that label

### Requirement: Stratified accuracy reporting
After training, the system MUST report held-out accuracy stratified by file format and by duration bucket, and MUST report accuracy per label alongside each label's prevalence-derived baseline, in addition to the overall figure. Stratified reporting exists so that divergence across strata — which indicates the model is reading file provenance or duration rather than audio content — is visible to the user. Per-label reporting exists so that a label performing poorly cannot be concealed by a high overall figure driven by a common label.

#### Scenario: Format-stratified report
- **WHEN** training completes on a library containing both mp3 and m4a files
- **THEN** held-out accuracy is reported for mp3 tracks and m4a tracks separately alongside the overall figure

#### Scenario: Duration-stratified report
- **WHEN** training completes on a library with a wide duration range
- **THEN** held-out accuracy is reported per duration bucket alongside the overall figure

#### Scenario: Per-label report
- **WHEN** training completes on a library with an imbalanced label distribution
- **THEN** held-out accuracy is reported for each label individually, alongside that label's prevalence-derived baseline and example count

#### Scenario: Weak label not concealed by overall figure
- **WHEN** one label scores far below the others while the overall figure remains high
- **THEN** the weak label is visible in the report and is identified as such

## ADDED Requirements

### Requirement: Class imbalance handling measured, not assumed
Any change to the training objective intended to help under-represented labels MUST be evaluated over repeated held-out splits and reported per label, including its effect on the labels it does not help. Such a change MUST NOT be adopted on the basis of the overall accuracy figure alone.

#### Scenario: Imbalance handling evaluated per label
- **WHEN** a class-weighted objective is evaluated against the unweighted objective
- **THEN** the effect on every label is reported individually, including labels whose accuracy decreases

#### Scenario: Adoption requires measured benefit
- **WHEN** a class-weighted objective does not measurably improve the under-represented label over repeated splits
- **THEN** it is not adopted, and the measurement is reported

### Requirement: Feature layout recorded with the model
The trained model MUST record the feature layout it was trained under. Classification MUST refuse to apply a model whose recorded layout does not match the layout the current build produces.

#### Scenario: Layout recorded at training time
- **WHEN** a model is trained
- **THEN** the feature layout used to build its inputs is stored with the model weights and label map

#### Scenario: Layout mismatch refused
- **WHEN** a stored model's feature layout does not match the layout the current build produces
- **THEN** classification fails with an error naming both layouts and the action required, rather than producing predictions from mismatched features

### Requirement: Per-label threshold calibration
Training MUST calibrate a confidence threshold for each label on held-out data, and MUST store those thresholds with the model. A single threshold MUST NOT be assumed to suit labels of differing prevalence and quality.

#### Scenario: Thresholds calibrated per label
- **WHEN** training completes
- **THEN** a confidence threshold is calibrated for each label on held-out data and stored with the model

#### Scenario: Calibration reported
- **WHEN** thresholds are calibrated
- **THEN** each label's chosen threshold is reported alongside the performance it achieves at that threshold
