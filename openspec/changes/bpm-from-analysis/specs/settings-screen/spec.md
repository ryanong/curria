# Spec Delta

## ADDED Requirements

### Requirement: Library section offers to write measured BPMs
When the home can take BPMs and the measured tempo check has passed, the Library section MUST offer "Write measured BPMs to Music…", saying how many songs it would give a BPM. Choosing it MUST queue one waiting change per song and MUST NOT write anything; the changes MUST then wait in Sources for approval. Choosing it again MUST NOT queue a song twice. When the home cannot take BPMs, or the check has not passed, the section MUST say why instead.

#### Scenario: Queue the BPMs
- **WHEN** 322 songs have a sure measured tempo and no BPM in Music, and the user chooses "Write measured BPMs to Music…"
- **THEN** 322 BPM changes wait in Sources and Music is unchanged

#### Scenario: Chosen twice
- **WHEN** the user chooses it again before approving
- **THEN** no song has two BPM changes waiting

#### Scenario: Check not passed
- **WHEN** sure tempos agree with held-out file BPMs on 90% of songs
- **THEN** the section says measured BPMs are not yet reliable enough to write
