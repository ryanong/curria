# label-readiness Specification

## Purpose

Define how the system decides whether a label is fit to be predicted before its
predictions are trusted: per-label learning curves with plateau detection, a
chance baseline derived from the label's own prevalence, training-free embedding
separability, and a three-part readiness verdict that gates prediction
provenance rather than discarding predictions — including the candidate
suggestion and audit paths that keep the gate from deadlocking its own
resolution.
## Requirements
### Requirement: Per-label learning curve
The system MUST be able to measure, for a given label, how held-out performance varies with the number of training examples of that label. The measurement MUST subsample only the examples of the label under test, holding every other label's training examples fixed, and MUST evaluate every point on the curve against a held-out set that is not subsampled. Each point MUST be measured over multiple random draws and reported with a dispersion figure, not as a single value.

#### Scenario: Curve over example count
- **WHEN** a learning curve is requested for a label with 81 examples
- **THEN** held-out per-label accuracy is reported at increasing example counts up to 81, each point averaged over multiple random draws and accompanied by a dispersion figure

#### Scenario: Held-out set held constant
- **WHEN** a learning curve is measured at two different example counts
- **THEN** both points are evaluated against the identical held-out set, so that only the training example count differs between them

#### Scenario: Other labels unaffected
- **WHEN** a learning curve is measured for LYRICAL
- **THEN** the training examples for FLOWING, STILL and STACATO are identical at every point on the curve

### Requirement: Plateau detection
The learning curve MUST report whether a label's performance is still improving with additional examples or has plateaued. When the measurement cannot distinguish between the two at the available example counts, the system MUST report that the result is inconclusive rather than assert a plateau.

#### Scenario: Still climbing
- **WHEN** a label's measured accuracy continues to rise beyond the dispersion of neighbouring points as examples are added
- **THEN** the report states that additional examples are expected to help

#### Scenario: Plateaued
- **WHEN** a label's measured accuracy stops rising while examples continue to be added
- **THEN** the report states that additional examples are not expected to help

#### Scenario: Inconclusive
- **WHEN** the dispersion at each point exceeds the difference between points
- **THEN** the report states the result is inconclusive and MUST NOT report a plateau or a required example count

### Requirement: Smallest sufficient example count
When a label's curve reaches the readiness bar, the system MUST report the smallest measured example count at which the bar is met. This figure is the basis for advising the user how many further tracks to label.

#### Scenario: Bar reached below the available count
- **WHEN** a label meets the bar at 60 examples and has 81
- **THEN** the report states that 60 examples were sufficient

#### Scenario: Bar not reached
- **WHEN** a label does not meet the bar at any measured example count
- **THEN** the report states the bar was not reached and reports the trend instead of a sufficient count

### Requirement: Per-label chance baseline
The system MUST compute, for each label, a baseline derived from that label's prevalence in the labeled set, and MUST report per-label accuracy against that baseline. Overall accuracy MUST NOT be used as evidence of a single label's performance.

#### Scenario: Rare label baseline
- **WHEN** a label is present on 81 of 917 labeled tracks
- **THEN** its prevalence-derived baseline is reported alongside its measured accuracy

#### Scenario: Above chance but below the bar
- **WHEN** a label scores measurably above its prevalence baseline but below the usefulness floor
- **THEN** the label is reported as not ready, and the report states that beating chance is not sufficient

### Requirement: Embedding separability measured without training
The system MUST compute a separability statistic for each label directly from the stored embeddings, without training a classifier. The statistic MUST express how distinguishable a label's examples are from the examples of other labels.

#### Scenario: Separability available before training
- **WHEN** separability is requested for a label
- **THEN** the statistic is computed from stored embeddings alone, with no classifier training performed

#### Scenario: Label not expressible in the feature space
- **WHEN** a label's examples are not separable from other labels' examples
- **THEN** the report states that additional examples of that label are unlikely to help, and identifies the feature space as the limiting factor

### Requirement: Three-part readiness verdict
The system MUST produce a per-label readiness verdict combining an accuracy criterion measured against the label's own prevalence baseline, a minimum example count criterion, and a separability criterion. The verdict MUST record which criteria passed and which failed, and MUST record the prevalence and library composition under which it was measured.

#### Scenario: Verdict records failing criterion
- **WHEN** a label meets the example-count criterion but fails the accuracy criterion
- **THEN** the verdict is "not ready" and identifies the accuracy criterion as the cause

#### Scenario: Verdict records measurement context
- **WHEN** a readiness verdict is produced
- **THEN** the label's prevalence and the labeled-set composition at measurement time are stored with the verdict

#### Scenario: Verdict is comparable across library versions
- **WHEN** a label's verdict is compared against an earlier verdict measured at a different prevalence
- **THEN** the difference in prevalence is visible, so that an accuracy change caused by composition is not mistaken for a change in model quality

### Requirement: Readiness verdicts persisted
Readiness verdicts and the calibrated thresholds derived from them MUST be stored, keyed by label and by the model they were measured against. Learning-curve evidence MUST be stored with them when it was measured. A verdict measured without a learning curve MUST be reported with the most recent learning-curve findings for that label and the date of those findings.

#### Scenario: Verdict retrievable after training
- **WHEN** a readiness run completes
- **THEN** the verdict, thresholds and any learning-curve evidence are stored and remain retrievable without re-measuring

#### Scenario: Verdict tied to a model
- **WHEN** a new model is trained
- **THEN** verdicts measured against the previous model are distinguishable from verdicts measured against the new one

#### Scenario: Verdict from a background update
- **WHEN** a background update measures STILL without a learning curve
- **THEN** the new verdict is stored, and whether more examples are expected to help is reported from the last full check, with its date

### Requirement: Readiness report command
The system MUST provide a command that reports, for every label, its readiness verdict, example count, measured accuracy, prevalence baseline, separability and — where the bar is unmet — what the evidence implies about labeling more tracks.

#### Scenario: Readiness report
- **WHEN** the readiness report is run on a library with a rare, weak label
- **THEN** every label is listed with its verdict and the criteria behind it, and the weak label is identified along with whether more examples are expected to help

### Requirement: Candidate suggestion independent of model readiness
The system MUST be able to suggest tracks for a given label using similarity to that label's positive examples (fit ≥ 4). This suggestion path MUST NOT require the label to be ready, and MUST NOT require a trained classifier.

Tracks may carry several labels, so a track is a candidate for a label when it has no fit for that label. Tracks with any fit for the requested label, positive or negative, MUST NOT be suggested; tracks with fits only for other labels MUST remain candidates. A `suggested` row with no fit MUST NOT affect whether a track is a candidate: the track remains a candidate until the user rates it.

#### Scenario: Suggestions for an unready label
- **WHEN** candidates are requested for a label whose readiness verdict is "not ready"
- **THEN** ranked candidate tracks are returned, so that the gate cannot prevent the user from obtaining the labels needed to clear it

#### Scenario: Suggestions without a trained model
- **WHEN** candidates are requested and no trained model exists
- **THEN** ranked candidate tracks are returned based on embedding similarity to existing positive examples

#### Scenario: Tracks already carrying the label are not suggested
- **WHEN** candidates are requested for LYRICAL and some tracks have LYRICAL fit 5 and others fit 1
- **THEN** none of those tracks appear among the candidates

#### Scenario: Tracks with other labels remain candidates
- **WHEN** candidates are requested for LYRICAL and a track has only a FLOWING row
- **THEN** the track is eligible and ranked by similarity like any other candidate

#### Scenario: Predicted tracks remain candidates
- **WHEN** candidates are requested for LYRICAL after `curria classify` has created unrated LYRICAL suggestions
- **THEN** those tracks are still eligible candidates and are ranked by similarity like any other candidate

### Requirement: Guided selection validated against random selection
Any guided candidate-selection strategy MUST be validated by comparing it against random selection on the same learning-curve protocol before it is recommended to the user. A guided strategy MUST NOT be presented as more label-efficient unless it is measured to reach the readiness bar with fewer examples than random selection.

#### Scenario: Guided beats random
- **WHEN** guided selection reaches the bar with fewer examples than random selection under the same protocol
- **THEN** guided selection is reported as the recommended strategy, with the measured saving stated

#### Scenario: Guided does not beat random
- **WHEN** guided selection does not reach the bar with fewer examples than random selection
- **THEN** guided selection MUST NOT be recommended, and the comparison is reported

### Requirement: Audit subset excluded from guided selection
The system MUST retain a randomly drawn subset of labeled tracks that is never produced by guided selection, and MUST report accuracy on that subset separately from overall held-out accuracy.

#### Scenario: Audit accuracy reported separately
- **WHEN** tracks have been added to a label through guided selection
- **THEN** accuracy on the randomly drawn audit subset is reported alongside overall held-out accuracy, so that narrowing of the label is detectable

### Requirement: Stable held-out group
Whether a track is held out for measurement MUST depend only on the track itself, so that adding, removing or rating other tracks does not move it. Copies of the same song MUST be on the same side, so that no held-out song has a copy in training.

#### Scenario: New song tagged
- **WHEN** one more song is tagged and readiness is measured again
- **THEN** every previously tagged song is on the same side as before

#### Scenario: Copies stay together
- **WHEN** two tagged tracks have the same title and artist
- **THEN** both are held out or both are used for training

### Requirement: Only clear answers measure readiness
A label's recall, precision, threshold, separability and example count MUST be measured only on tracks that are a positive or negative example for it. Partly examples and unrated suggestions MUST NOT count for or against the label.

#### Scenario: Partly does not count as an example
- **WHEN** a label has 45 positive and 10 partly examples and the bar needs 50
- **THEN** its example count is 45 and it is not ready

#### Scenario: Partly is neither right nor wrong
- **WHEN** a held-out track is partly LYRICAL
- **THEN** LYRICAL's recall and precision are the same whatever the model predicts for it
