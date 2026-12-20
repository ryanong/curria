# genre-tags Specification

## Purpose

Keep a song's genre field and its curria tags in step: read the DJ's genre tokens as tags, remember the tokens the user ignores, and write tag changes back into the genre tag of the audio file.

## Requirements

### Requirement: Genre split into tokens
The genre field MUST be split into tokens on `;`, `,` and `/`. Each token MUST be trimmed, and empty tokens dropped. Tokens MUST be compared ignoring capitals and surrounding spaces.

#### Scenario: Mixed separators
- **WHEN** a song's genre is `Deep House; Tribal, afro / `
- **THEN** its tokens are `Deep House`, `Tribal` and `afro`

#### Scenario: Same token in different cases
- **WHEN** one song has the genre `deep` and another has `DEEP`
- **THEN** both carry the same token

### Requirement: Matching tokens give confirmed labels
A genre token that matches a tag's name, ignoring capitals and surrounding spaces, MUST give the song a confirmed label for that tag on sync.

#### Scenario: Existing tag
- **WHEN** a FLOWING tag exists and a song's genre contains `flowing`
- **THEN** after sync the song has a confirmed FLOWING label

### Requirement: Ignored genres
The system MUST keep a list of ignored genre tokens. An ignored token MUST NOT be offered as a new tag, MUST NOT give labels, and MUST NOT be changed by write-back.

#### Scenario: Ignored token on sync
- **WHEN** `Electronic` is ignored and a newly synced song has the genre `Electronic`
- **THEN** the user is not asked about `Electronic`, and the song gets no label from it

### Requirement: Tag changes written to the audio file
When a song gains or loses a tag, by any means, the genre tag of every audio file for that song, duplicates included, MUST be rewritten right away without asking. The tag's name in curria MUST be added or removed. Tokens that do not match a tag MUST be kept in their order. Tokens MUST be joined with `; `.

#### Scenario: Tag added
- **WHEN** a song whose file genre is `Deep House, Tribal` gains the FLOWING tag
- **THEN** its file genre becomes `Deep House; Tribal; FLOWING`

#### Scenario: Tag removed
- **WHEN** a song whose file genre is `Deep House; flowing` loses the FLOWING tag
- **THEN** its file genre becomes `Deep House`

#### Scenario: Duplicate copies
- **WHEN** a song has two copies and gains a tag
- **THEN** both files' genre tags are rewritten

### Requirement: Writes do not block the user
Genre writes MUST happen in the background. The app MUST stay usable while they run and MUST show progress when many files are being written. A file that cannot be written MUST be reported to the user and tried again on the next sync. Writes MUST NOT wait for the home's DJ app to close.

#### Scenario: Unwritable file
- **WHEN** a song's file is on a disconnected drive and the song gains a tag
- **THEN** the label is kept, the user is told the file could not be written, and the write is tried again on the next sync

### Requirement: Undo reverses genre writes
Undoing a tag change MUST also restore the genre tag of the affected files.

#### Scenario: Undo a tag
- **WHEN** the user adds FLOWING to a song and then undoes it
- **THEN** the song's file genre no longer contains FLOWING
