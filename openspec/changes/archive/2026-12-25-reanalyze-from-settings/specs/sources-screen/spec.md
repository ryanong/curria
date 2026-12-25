## ADDED Requirements

### Requirement: An update shows how long it has left
While an update runs, its progress MUST show roughly how much time the current step has left, worked out from how fast that step has gone so far, and MUST revise it as the step goes on. It MUST NOT show a time before the step has made enough progress to judge.

#### Scenario: Partway through listening
- **WHEN** the listening step has taken two minutes to do a quarter of its songs
- **THEN** the progress says about six minutes are left

#### Scenario: Just started
- **WHEN** a step has only just begun
- **THEN** no time left is shown
