## MODIFIED Requirements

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

### Requirement: Labels reconstructed as of a date
The system MUST be able to compute every pair's fit as of a given time, as the fit of the pair's latest event at or before that time. A pair with no event at or before that time, or whose latest such event is a withdrawal, MUST be treated as having no fit.

#### Scenario: Label rejected after a date
- **WHEN** a row was seeded at fit 4 on 2026-01-10 and rated 1 on 2026-06-02, and fits are requested as of 2026-03-01
- **THEN** the pair's fit as of that date is 4

#### Scenario: Withdrawn after a date
- **WHEN** a row was seeded by sync at fit 4 on 2026-01-10 and withdrawn by sync on 2026-06-02
- **THEN** its fit as of 2026-03-01 is 4, and as of 2026-07-01 it has no fit
