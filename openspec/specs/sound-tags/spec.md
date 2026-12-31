# sound-tags Specification

## Purpose

Give the user tags that describe a plain sound, found by likeness to a phrase in their own words with a line they set themselves, so that they apply instantly and need no teaching.

## Requirements

### Requirement: Made from the user's words
The user MUST be able to make a sound tag from any phrase the listening model can read. The phrase, without spaces around it, MUST be the tag's name. A phrase the model cannot read MUST be refused with a message saying so.

#### Scenario: Own phrase
- **WHEN** the user describes "singing bowls" and saves it with 12 songs above the line
- **THEN** a sound tag "singing bowls" exists and those 12 songs have it

#### Scenario: Unreadable
- **WHEN** the user describes a sound in a script the model cannot read
- **THEN** the app says it cannot read those words, and no sound tag is made

### Requirement: Names a sound tag cannot have
A sound tag MUST NOT be saved under the name of a personal tag, under a genre that a song in the library already has, or under a name holding `;`, `,` or `/`. Names MUST be compared ignoring capitals. The app MUST say why before the user moves the line, and MUST NOT change any file.

#### Scenario: Already a genre
- **WHEN** songs in the library have the genre `House` and the user describes "house"
- **THEN** the app says songs already have that genre and asks for another phrase, and no file's genre changes

#### Scenario: A separator
- **WHEN** the user describes "warm, slow piano"
- **THEN** the app asks for a phrase without commas

### Requirement: Same phrase opens the same tag
Describing a sound that is already a sound tag, ignoring capitals, MUST open that sound tag and MUST NOT make a second one. During the import review it MUST instead say that the user already has that sound tag, and MUST keep the review open with its choices.

#### Scenario: Described again
- **WHEN** "piano house" is a sound tag and the user describes "Piano House"
- **THEN** the songs of "piano house" open

#### Scenario: Described again during the import
- **WHEN** "piano house" is a sound tag and the user describes "Piano House" in the import review
- **THEN** the app says they already have "piano house", and the review stays open

### Requirement: The line belongs to the tag
Each sound tag MUST keep the likeness at which its line stands. Only the user MUST be able to move it. A new version of the app MUST NOT change the line of a saved sound tag, including one made from a suggestion.

#### Scenario: Moved
- **WHEN** "deep sub bass" has 97 songs and the user moves its line to the 40th song and keeps it
- **THEN** 40 songs have it, and it is removed from the other 57

#### Scenario: App updated
- **WHEN** a new version ships another line for the suggestion "tribal drums", which the user has saved
- **THEN** the same songs have the user's "tribal drums" as before

### Requirement: Suggested sounds
The app MUST ship a short list of suggested sounds, each with a line set by listening. A suggestion MUST NOT tag any song until the user saves it. Once saved it MUST behave as any other sound tag.

#### Scenario: Not saved
- **WHEN** the user has never saved "ambient drone"
- **THEN** no song has it and no file's genre holds it because of curria

#### Scenario: Saved
- **WHEN** the user saves "ambient drone"
- **THEN** its line can be moved and it can be removed, as with one the user described

### Requirement: Where the line starts
For a phrase the user typed, the line MUST start where likeness levels off among the closest 10% of the songs listened to, with at least one song above it. Songs less than 20% alike MUST NOT start above it, unless no song is 20% alike. For a suggestion it MUST start at the line shipped with it.

#### Scenario: Typed phrase
- **WHEN** the user describes "singing bowls", four songs are about 90% alike and all others 30% or less
- **THEN** the line starts below the fourth song

#### Scenario: Levels off below 20%
- **WHEN** likeness levels off at 10% for "solo piano" and 30 songs are at least 20% alike
- **THEN** the line starts below the 30th song

### Requirement: Membership by likeness
A song MUST have a sound tag exactly when its likeness to the phrase is at or above the tag's line, unless the user switched that sound tag on or off for that song. Membership MUST apply as soon as the sound tag is saved or its line is kept, and to a new song as soon as its embedding exists.

#### Scenario: Saved
- **WHEN** the user saves "tribal drums" and 214 songs are at or above its line
- **THEN** those 214 songs have the sound tag immediately

#### Scenario: New song
- **WHEN** a new song is ingested and its likeness to a saved phrase is above the line
- **THEN** it has that sound tag once ingestion finishes

### Requirement: Switched by hand
The user MUST be able to switch a sound tag off for a song that has it, and on for a song that does not. The choice MUST be kept for good, through new analyses and moves of the line, and MUST be written to the song's genre like any change.

#### Scenario: Switched off stays off
- **WHEN** the user switches "tribal drums" off for Farewell Waltz and the song is analysed again above the line
- **THEN** Farewell Waltz still does not have "tribal drums"

#### Scenario: Switched on
- **WHEN** the user adds "female vocal" to a song below its line
- **THEN** the song has "female vocal" and keeps it

#### Scenario: Line moved past it
- **WHEN** Farewell Waltz is switched off for "tribal drums" and the user moves the line further down
- **THEN** Farewell Waltz still does not have "tribal drums"

### Requirement: Not trained
Sound tags MUST NOT be used as training examples, MUST NOT be offered for teaching, and MUST NOT appear in readiness checks.

#### Scenario: Training
- **WHEN** classifiers are trained
- **THEN** no sound tag membership is used as a label

### Requirement: Written to genre
A sound tag MUST be written to the genre of its songs' files like any tag, using the term as its name. Removing a sound tag MUST remove it from those files.

#### Scenario: Remove a sound tag
- **WHEN** the user removes the "piano" sound tag
- **THEN** `piano` is removed from the genre of every file it was written to

### Requirement: Kept apart from personal tags
Tag lists MUST show whether each tag is a personal tag or a sound tag. A sound tag MUST NOT become a personal tag, and a name MUST NOT be both.

#### Scenario: Name clash
- **WHEN** a personal tag `Piano` exists and the user picks the term "piano"
- **THEN** the app says the name is taken and does not save
