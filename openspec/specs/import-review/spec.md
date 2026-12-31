# import-review Specification

## Purpose

After a sync, let the user turn the genre tokens and playlists they already keep into tags or sets in one review, so curria starts with the DJ's own vocabulary and asks about each item only once.

## Requirements

### Requirement: Review new genre tokens
After a sync, every genre token that is neither a tag nor ignored MUST be offered for review once, with the number of songs carrying it. The user MUST be able to make it a tag or ignore it. Unanswered tokens MUST stay offered.

#### Scenario: Make a tag
- **WHEN** 42 songs carry `Tribal` and the user makes it a tag
- **THEN** a TRIBAL tag exists and those 42 songs have confirmed TRIBAL labels

#### Scenario: Ignore
- **WHEN** the user ignores `Electronic`
- **THEN** `Electronic` joins the ignored genres and is not offered again

### Requirement: Review new playlists
After a sync, every playlist not yet reviewed MUST be offered once as tag, set or ignore. A playlist made a tag MUST give its songs confirmed labels. A playlist made a set MUST become one. An ignored playlist MUST NOT be offered again.

#### Scenario: Playlist as tag
- **WHEN** the user makes the 80-song playlist `Peak Tech` a tag
- **THEN** a PEAK TECH tag exists and those 80 songs have confirmed labels

### Requirement: Pre-filled playlist guess
Each playlist MUST be shown with a guess the user can change. A smart playlist MUST be guessed a tag. A playlist whose name holds a date, or that sits in a folder named like `Sets` or `Gigs`, MUST be guessed a set. Otherwise a playlist with more than 45 songs MUST be guessed a tag, and any other a set. Nothing MUST be applied until the user confirms.

#### Scenario: Large crate
- **WHEN** a plain playlist `Afro` has 120 songs
- **THEN** it is guessed a tag

#### Scenario: Dated set
- **WHEN** a 70-song playlist is named `2025-11-02 Sunday Wave`
- **THEN** it is guessed a set

### Requirement: Same name means one tag
A genre token and a playlist whose names match, ignoring capitals and surrounding spaces, MUST become one tag when made tags.

#### Scenario: Genre and playlist both named Deep
- **WHEN** the user makes the genre `deep` and the playlist `Deep` tags
- **THEN** one DEEP tag exists holding the songs of both

### Requirement: Review in steps
The review MUST go through playlists, then genres, then sounds, each on its own page with Back and Next. Keys 1, 2 and 3 MUST choose tag, set or ignore for the selected playlist, and 1 and 2 tag or ignore for the selected genre. Anything left undecided MUST be ignored when the user finishes, after saying so. An item chosen as a tag with fewer songs than readiness needs MUST say how many it has and needs. Selecting an item MUST list its songs, playable.

#### Scenario: Undecided on finish
- **WHEN** the user finishes with four genres undecided
- **THEN** the app says four will be ignored, and they join the ignored genres

#### Scenario: Too few
- **WHEN** the user chooses a 38-song playlist as a tag and readiness needs 50
- **THEN** its row says 38 of 50

### Requirement: Where the user is in the import
Each step of the import MUST show the three steps, which one is open, and which are done.

#### Scenario: Second step
- **WHEN** the user is choosing what to do with genres
- **THEN** "Crates or sets" is marked done and "Genres" is marked open, step 2 of 3

### Requirement: Find a playlist
The playlists step MUST let the user narrow the list by name and by folder.

#### Scenario: Filter
- **WHEN** the user types "deep"
- **THEN** only playlists whose names hold "deep" are listed, and choices already made are kept

### Requirement: Say what finishing makes
The last step's button MUST say how many trained tags, sets and sound tags finishing will make.

#### Scenario: Finish
- **WHEN** the user chose 9 playlists or genres to train, 4 sets and 2 sounds
- **THEN** the button reads "Finish: 9 train tags, 4 sets, 2 sound tags"

### Requirement: Make sound tags during the import
The sounds step MUST let the user describe a sound or start from a suggestion, move its line and save it, as on the page for a new sound tag. Saving MUST return to the start of the step, which MUST list the sound tags made so far, so the user can make another.

#### Scenario: Two sounds
- **WHEN** the user saves "piano house" and then "singing bowls" in the sounds step
- **THEN** both are listed as made, and the last button counts 2 sound tags
