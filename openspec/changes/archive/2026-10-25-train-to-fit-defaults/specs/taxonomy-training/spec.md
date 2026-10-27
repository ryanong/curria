## ADDED Requirements

### Requirement: Default training settings fit the head
The train command's default epoch count and learning rate MUST be large enough for the linear head to fit a library of around a thousand labeled tracks, so that a readiness verdict reflects the labels rather than an unfinished fit. The defaults MUST be 500 epochs at learning rate 0.01, and the `--epochs` and `--lr` flags MUST override them. Readiness learning curves MUST use the same settings as the production fit.

#### Scenario: Defaults applied
- **WHEN** `curria train` is run without `--epochs` or `--lr`
- **THEN** the classifier is trained for 500 epochs at learning rate 0.01

#### Scenario: Overrides respected
- **WHEN** `curria train --epochs 100 --lr 0.001` is run
- **THEN** the classifier is trained for 100 epochs at learning rate 0.001
