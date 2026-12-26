# Spec Delta

## ADDED Requirements

### Requirement: Audio fingerprint
Analysis MUST take an audio fingerprint of each song from its decoded audio, such that two files of the same recording match despite different formats, bitrates, tags or a few seconds of added or trimmed silence at the start. The fingerprint MUST be computed on this computer and MUST NOT be sent anywhere.

#### Scenario: Re-encoded copy
- **WHEN** a song and its 64 kbps AAC re-encode are analyzed
- **THEN** their fingerprints match over the whole song

#### Scenario: Different songs
- **WHEN** two different songs are analyzed
- **THEN** their fingerprints do not match
