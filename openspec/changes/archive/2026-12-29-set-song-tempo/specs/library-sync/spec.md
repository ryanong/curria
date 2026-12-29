# Spec Delta

## MODIFIED Requirements

### Requirement: Measured BPM written to the home on approval
A client MUST be able to queue, for each song that has no BPM in the home and has a tempo the user set or a sure measured one, a change that gives the song that BPM, the user's first. Queuing MUST NOT write anything. Approving MUST set the BPM in the home, as a whole number, only if the song still has no BPM there; a song that has gained one MUST be left alone and reported. The Apple Music home MUST support this write. Other home kinds MUST report it as unsupported.

#### Scenario: Approved
- **WHEN** a change giving Train 84 BPM is approved and Train has no BPM in Music
- **THEN** Train has 84 BPM in Music

#### Scenario: Song gained a BPM meanwhile
- **WHEN** a change giving Train 84 BPM is approved but Train now has 85 BPM in Music
- **THEN** Train keeps 85 and the change is reported as not written

#### Scenario: Unsupported home
- **WHEN** the home is a Traktor collection
- **THEN** no BPM change is queued and the user is told the home cannot take BPMs

## ADDED Requirements

### Requirement: Waiting BPM follows the user's tempo
Setting or taking back a song's tempo MUST update a BPM change already waiting for that song, or remove it when the song has no BPM left to offer. It MUST NOT write anything to the home.

#### Scenario: Tempo set while a change waits
- **WHEN** a change giving Train 142 BPM waits for approval and the user sets Train to 71
- **THEN** the waiting change gives Train 71 BPM, and Music is unchanged
