## MODIFIED Requirements

### Requirement: Configurable confidence threshold
The classify command MUST apply the per-label confidence threshold calibrated at training time for each label. Labels with confidence below their own threshold MUST NOT be assigned. The command MUST accept a `--threshold` flag that overrides the calibrated thresholds with a single value for every label, for diagnostic use.

#### Scenario: Calibrated thresholds applied by default
- **WHEN** `curria classify` is run against a model carrying calibrated per-label thresholds
- **THEN** each label is assigned using its own calibrated threshold rather than a single shared cutoff

#### Scenario: Custom threshold
- **WHEN** `curria classify --threshold 0.7` is run
- **THEN** the calibrated thresholds are overridden and only labels with sigmoid output ≥ 0.7 are assigned to each track

#### Scenario: Model without calibrated thresholds
- **WHEN** `curria classify` is run against a model trained before per-label calibration existed
- **THEN** a single default cutoff is applied to every label and the report states that thresholds were not calibrated for this model

## ADDED Requirements

### Requirement: Unready labels are not published as reliable predictions
Classification MUST consult each label's readiness verdict. Predictions for a label that has not met the readiness bar MUST NOT be stored with the same provenance as predictions for labels that have. Such predictions MUST be distinguishable in the database and MUST be excluded from default listings.

#### Scenario: Unready label prediction marked
- **WHEN** a track is classified and a label whose verdict is "not ready" exceeds its threshold
- **THEN** the prediction is stored with a provenance distinguishing it from predictions of ready labels, and is excluded from default listings

#### Scenario: Ready label prediction unaffected
- **WHEN** a track is classified and a label whose verdict is "ready" exceeds its threshold
- **THEN** the prediction is stored and listed as before

#### Scenario: Gate does not silently discard
- **WHEN** predictions are withheld for an unready label
- **THEN** they remain inspectable rather than being discarded, so that the label's failure can be diagnosed

### Requirement: Gated labels reported
After classification, the system MUST report which labels were gated and which readiness criterion each failed.

#### Scenario: Gated labels named in summary
- **WHEN** `curria classify` completes on a library where one label is not ready
- **THEN** the summary names that label, states that its predictions were gated, and identifies the criterion it failed

#### Scenario: No labels gated
- **WHEN** every label has met the readiness bar
- **THEN** the summary reports that no labels were gated

### Requirement: Gate can be disabled
The system MUST provide a flag that disables the readiness gate, restoring unconditional classification behaviour.

#### Scenario: Gate disabled
- **WHEN** classification is run with the gate disabled
- **THEN** predictions for every label are stored with ordinary provenance, and the report states the gate was disabled

### Requirement: Unverified models are not gated
A model against which no readiness measurement has been performed MUST be treated as unverified rather than unready, and MUST NOT have its predictions gated. The system MUST report that readiness is unverified.

#### Scenario: Model predating readiness measurement
- **WHEN** `curria classify` is run against a model with no stored readiness verdicts
- **THEN** predictions are stored with ordinary provenance and the report states that label readiness is unverified
