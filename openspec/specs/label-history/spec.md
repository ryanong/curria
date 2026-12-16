# label-history Specification

## Purpose
Define what is kept so labels and models can be compared over time: an
append-only log of every fit set, review status derived from it, labels
reconstructed as of a date, and the score every model gave every pair.
## Requirements
### Requirement: Append-only label event log
Every fit the user sets, every change to a row's fit, the row's creation with a fit, and every withdrawal of a row's fit by sync MUST each append an event recording the track, label, new fit, source, and time. The source MUST be one of `seed`, `user`, `migration`, or `sync`. A withdrawal event MUST record no fit. Events MUST never be updated or deleted except when their track is removed.

#### Scenario: Fit changed twice
- **WHEN** a seeded row (fit 4) is rated 5 and later rated 3
- **THEN** three events exist for the pair, in order: `seed` 4, `user` 5, `user` 3

#### Scenario: User confirming an unchanged fit is logged
- **WHEN** the user sets a row's fit to the value it already has
- **THEN** a `user` event is appended, because confirming a fit is a review

#### Scenario: Re-seeding an existing pair is not logged
- **WHEN** a seed import includes a pair that already has a row
- **THEN** no event is appended

#### Scenario: Sync withdrawal is logged without a fit
- **WHEN** a track holding fit 5 for `flow` leaves the `flow` training playlist and sync runs
- **THEN** a `sync` event with no fit is appended and the row's fit becomes empty

### Requirement: Review status derived from history
A row MUST be treated as unreviewed when it has no fit, or when its latest event's source is not `user`. Review status MUST NOT be stored as a separate field.

#### Scenario: Seed fit is unreviewed
- **WHEN** a row has fit 4 from a `seed` event and no later events
- **THEN** the row is reported as unreviewed

#### Scenario: Deliberate 4 is reviewed
- **WHEN** the user rates a seeded row 4
- **THEN** the fit is unchanged, a `user` event is appended, and the row is reported as reviewed

### Requirement: Labels reconstructed as of a date
The system MUST be able to compute every pair's fit as of a given time, as the fit of the pair's latest event at or before that time. A pair with no event at or before that time, or whose latest such event is a withdrawal, MUST be treated as having no fit.

#### Scenario: Label rejected after a date
- **WHEN** a row was seeded at fit 4 on 2026-01-10 and rated 1 on 2026-06-02, and fits are requested as of 2026-03-01
- **THEN** the pair's fit as of that date is 4

#### Scenario: Withdrawn after a date
- **WHEN** a row was seeded by sync at fit 4 on 2026-01-10 and withdrawn by sync on 2026-06-02
- **THEN** its fit as of 2026-03-01 is 4, and as of 2026-07-01 it has no fit

### Requirement: Scores recorded per model
The classifier's score for a (track, label) pair MUST be stored keyed by the model that produced it, for every pair the model scored, whether or not the score clears the label's threshold. Each score MUST record whether the model was ready for the label when it scored it. Scores from earlier models MUST be kept when a later model scores the same pair, except that a background update's model and its scores MUST be replaced by those of the next background update.

#### Scenario: Below-threshold score kept
- **WHEN** model 7 scores a track 0.12 for LYRICAL and the LYRICAL threshold is 0.5
- **THEN** a score of 0.12 for model 7 is stored, and no LYRICAL row is created

#### Scenario: Retrain keeps earlier scores
- **WHEN** model 3 and then model 7 score the same track for LYRICAL, both trained with `curria train`
- **THEN** both scores are stored, each with its model id

#### Scenario: Background updates do not pile up
- **WHEN** twenty background updates run after model 7 was trained with `curria train`
- **THEN** scores are stored for model 7 and for the latest background update only

### Requirement: Scoring coverage is answerable
The system MUST be able to report, for a given model, which (track, label) pairs it has scored and which it has not.

#### Scenario: Never scored distinguished from scored low
- **WHEN** model 7 scored track A for LYRICAL at 0.05 and has not scored track B
- **THEN** track A is reported as scored and track B as not scored

