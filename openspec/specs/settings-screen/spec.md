# settings-screen Specification

## Purpose

Gives the user one screen for the app's preferences, the library's upkeep and the app's version, for things that have no other place in the app.

## Requirements

### Requirement: Settings shows its sections
The Settings screen MUST show, in order, About, Sound, Song keys, Readiness bar, Library and Models. It MUST fit the smallest window, 960 by 600, by scrolling.

#### Scenario: Opening Settings
- **WHEN** the user opens Settings
- **THEN** the About, Sound, Song keys, Readiness bar, Library and Models sections are shown in that order

### Requirement: About shows the version
About MUST show the app's version. A build that is not a release MUST be marked Dev.

#### Scenario: Release build
- **WHEN** the user opens Settings in the released 0.2.0 app
- **THEN** About shows "Curria 0.2.0"

#### Scenario: Development build
- **WHEN** the user opens Settings in an app started with cargo run at version 0.2.0
- **THEN** About shows "Curria 0.2.0 (Dev)"

### Requirement: About credits licences
About MUST show the app's licence and, for each model, its name, source and licence.

#### Scenario: A model's licence
- **WHEN** the user opens About
- **THEN** each listening model is shown with its source and licence

### Requirement: Library section shows the library
The Library section MUST show where the library file is, its size on disk, and how many songs, tags and sets it holds. It MUST offer to show the file in Finder.

#### Scenario: Library facts
- **WHEN** the library holds 1,200 songs, 8 tags and 5 sets
- **THEN** the Library section shows those counts, the library's path and its size

### Requirement: Models section shows model files
The Models section MUST show how much disk the downloaded model files use, and MUST offer to show them in Finder.

#### Scenario: Models downloaded
- **WHEN** the listening models are downloaded
- **THEN** the Models section shows their total size

### Requirement: Library section offers to measure every song again
The Library section MUST offer "Analyze all songs again…" and "Listen to all songs again…". Each MUST ask for confirmation, saying roughly how long it takes for the library's songs, before doing anything. Confirming MUST request it from the library and start an update; cancelling MUST change nothing.

#### Scenario: Confirmed
- **WHEN** the user chooses "Analyze all songs again…" and confirms
- **THEN** an update starts and analyzes every song

#### Scenario: Cancelled
- **WHEN** the user chooses "Listen to all songs again…" and cancels
- **THEN** no update starts and nothing is requested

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

### Requirement: Library section opens the hidden songs
The Library section MUST offer View hidden songs, with how many there are, which opens the list of them. The list MUST offer a way back to Settings.

#### Scenario: Three hidden
- **WHEN** three songs are hidden and the user opens Settings
- **THEN** View hidden songs says 3, and choosing it lists those songs

### Requirement: Song keys can be chosen
The Song keys section MUST offer Camelot, Musical and Both, each with an example, and mark the one chosen.

#### Scenario: Choose both
- **WHEN** Camelot is chosen and the user chooses Both
- **THEN** Both is marked, and songs show both keys
