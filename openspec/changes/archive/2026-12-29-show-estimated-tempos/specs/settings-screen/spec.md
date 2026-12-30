# Spec Delta

## MODIFIED Requirements

### Requirement: Library section offers to write measured BPMs
When the home can take BPMs and the measured tempo check has passed, the Library section MUST offer to write sure BPMs to Music and, separately, to write estimated BPMs, each saying how many songs it would give a BPM. BPMs the user set MUST count among the sure ones. The offer of estimates MUST say that Music shows them as ordinary BPMs. Choosing either MUST queue one waiting change per song and MUST NOT write anything; the changes MUST then wait in Sources for approval, estimates marked as such. Choosing it again MUST NOT queue a song twice. When the home cannot take BPMs, or the check has not passed, the section MUST say why instead.

#### Scenario: Queue the BPMs
- **WHEN** 322 songs have a sure measured tempo and no BPM in Music, and the user chooses to write sure BPMs
- **THEN** 322 BPM changes wait in Sources, no estimate is among them, and Music is unchanged

#### Scenario: Queue the estimates
- **WHEN** 331 songs have an estimate and no BPM in Music, and the user chooses to write estimated BPMs
- **THEN** 331 BPM changes marked as estimates wait in Sources and Music is unchanged

#### Scenario: Chosen twice
- **WHEN** the user chooses it again before approving
- **THEN** no song has two BPM changes waiting

#### Scenario: Check not passed
- **WHEN** sure tempos agree with held-out file BPMs on 90% of songs
- **THEN** the section says measured BPMs are not yet reliable enough to write, and offers neither
