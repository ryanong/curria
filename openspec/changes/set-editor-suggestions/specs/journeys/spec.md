## MODIFIED Requirements

### Requirement: Find the next song
With a song selected in the set, the app MUST suggest songs not already in the set, each with a fit from 0 to 100%, best first, in one of two modes. The modes are "After this song" and "Between this and next". Similar, More intense and Calmer MUST narrow the suggestions by overall intensity, songs whose key is the same or blends MUST be marked, and a search MUST narrow them too.

#### Scenario: After this song
- **WHEN** the user selects Ke Ahi and chooses After this song
- **THEN** the suggestions are ordered by likeness to Ke Ahi, none is in the set

#### Scenario: Between this and next
- **WHEN** Ke Ahi is followed by Odo and the user chooses Between this and next
- **THEN** a song that starts like Ke Ahi ends and ends like Odo starts ranks above one that is only like Ke Ahi

#### Scenario: Last song
- **WHEN** the selected song is the last in the set
- **THEN** Between this and next is unavailable and After this song is used

#### Scenario: Calmer, without a search
- **WHEN** the user selects a song and chooses Calmer with an empty search
- **THEN** every listed song has a lower overall intensity and none is in the set

#### Scenario: Calmer, within a search
- **WHEN** the user has searched for "flowing and ethereal" and chooses Calmer
- **THEN** only results of that search that are calmer are listed

#### Scenario: Nothing fits
- **WHEN** no song fits
- **THEN** the app says so

## ADDED Requirements

### Requirement: After this song
In "After this song", the fit MUST measure how alike a song is to the selected song in sound, intensity, key and tempo.

#### Scenario: Near copy
- **WHEN** a song sounds like the selected song, at the same key and tempo
- **THEN** it is among the first suggestions

### Requirement: Between this and next
In "Between this and next", the fit MUST measure how well a song's opening meets the selected song's ending and its ending meets the next song's opening, in sound, intensity, key and tempo. A song that meets only one side MUST rank below one that meets both.

#### Scenario: One side only
- **WHEN** song A meets both Ke Ahi's ending and Odo's opening and song B meets only Ke Ahi's ending
- **THEN** A ranks above B

### Requirement: Set editor
Opening a set MUST show its picture split into its sections and its songs grouped under their sections, with each section's name, number of songs and length, beside the suggestions. The set MUST be editable whenever it is open, without an edit mode or a second size. Suggestions MUST be added by dragging or by an add button.

#### Scenario: Add from suggestions
- **WHEN** the user selects the fourth song and adds a suggestion with its add button
- **THEN** the suggestion becomes the fifth song of the same section

### Requirement: Hover the picture
Pointing at the set picture MUST name the song there, with its artist, and show how much of the set has played and how much is left at that point.

#### Scenario: Halfway
- **WHEN** the user points at the middle of a 70-minute set
- **THEN** the app shows the song there and about 35 minutes played and 35 left

## REMOVED Requirements

### Requirement: Small and expanded
**Reason**: The unified frame shows one set editor with suggestions beside it, so there is no second size.
**Migration**: Open a set from the sidebar; the suggestions panel replaces the narrow library list.
