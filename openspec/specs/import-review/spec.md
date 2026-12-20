# import-review Specification

## Purpose

After a sync, let the user turn the genre tokens and playlists they already keep into tags or journeys in one review, so curria starts with the DJ's own vocabulary and asks about each item only once.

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
After a sync, every playlist not yet reviewed MUST be offered once as tag, journey or ignore. A playlist made a tag MUST give its songs confirmed labels. A playlist made a journey MUST become a journey. An ignored playlist MUST NOT be offered again.

#### Scenario: Playlist as tag
- **WHEN** the user makes the 80-song playlist `Peak Tech` a tag
- **THEN** a PEAK TECH tag exists and those 80 songs have confirmed labels

### Requirement: Pre-filled playlist guess
Each playlist MUST be shown with a guess the user can change. A smart playlist MUST be guessed a tag. A playlist whose name holds a date, or that sits in a folder named like `Sets` or `Gigs`, MUST be guessed a journey. Otherwise a playlist with more than 45 songs MUST be guessed a tag, and any other a journey. Nothing MUST be applied until the user confirms.

#### Scenario: Large crate
- **WHEN** a plain playlist `Afro` has 120 songs
- **THEN** it is guessed a tag

#### Scenario: Dated set
- **WHEN** a 70-song playlist is named `2025-11-02 Sunday Wave`
- **THEN** it is guessed a journey

### Requirement: Same name means one tag
A genre token and a playlist whose names match, ignoring capitals and surrounding spaces, MUST become one tag when made tags.

#### Scenario: Genre and playlist both named Deep
- **WHEN** the user makes the genre `deep` and the playlist `Deep` tags
- **THEN** one DEEP tag exists holding the songs of both

### Requirement: Review in steps
The review MUST go through playlists, then genres, then sounds, each on its own page with Back and Next. Keys 1, 2 and 3 MUST choose tag, journey or ignore for the selected playlist, and 1 and 2 tag or ignore for the selected genre. Anything left undecided MUST be ignored when the user finishes, after saying so. An item chosen as a tag with fewer songs than readiness needs MUST say how many it has and needs. Selecting an item MUST list its songs, playable.

#### Scenario: Undecided on finish
- **WHEN** the user finishes with four genres undecided
- **THEN** the app says four will be ignored, and they join the ignored genres

#### Scenario: Too few
- **WHEN** the user chooses a 38-song playlist as a tag and readiness needs 50
- **THEN** its row says 38 of 50
