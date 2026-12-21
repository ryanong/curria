# journeys Specification

## Purpose

Let the user build a journey, an ordered set of songs in sections, beside their library, see how it rises and falls, and send it to their DJ app.

## Requirements

### Requirement: Keep journeys
The user MUST be able to create, name, open and delete journeys. Every change MUST be saved without being asked for.

#### Scenario: Reopen the app
- **WHEN** the user moves a song in a journey and closes the app
- **THEN** the journey opens with the song in its new place

### Requirement: Sections
A journey MUST hold its songs in one or more sections that the user can add, name, reorder and remove. Removing a section MUST keep its songs in the journey. A journey MUST always have at least one section.

#### Scenario: Remove a section
- **WHEN** the user removes Middle from Beginning, Middle and End
- **THEN** its songs are still in the journey, in the same order

### Requirement: Arrange by dragging
The user MUST be able to drag a song from the library to any place in the journey, drag a song to another place or section, and drag a section to another place. Where it will land MUST be shown while dragging. Everything dragging does MUST also be possible from the keyboard. A song MUST appear at most once in a journey.

#### Scenario: From the library
- **WHEN** the user drags a library song between the second and third songs of a section
- **THEN** it becomes the third song of that section

#### Scenario: Already in the journey
- **WHEN** the user drags in a song the journey already has
- **THEN** the song moves to the new place, and is not added twice

#### Scenario: Dropped elsewhere
- **WHEN** the user lets go of a song outside the journey
- **THEN** the journey is unchanged

### Requirement: See the whole journey
The journey MUST be shown as one picture of its songs in order, each as wide as it is long, with the height and colour of its intensity, and with its tag marked beneath it. The number of songs and the total length MUST be shown. Selecting a song in the picture MUST select it in the list.

#### Scenario: Long and short song
- **WHEN** a journey has a 3-minute and a 6-minute song
- **THEN** the second is twice as wide in the picture

### Requirement: Small and expanded
The journey MUST be viewable small beside the library and expanded with the library as a narrow list. Both MUST offer the same songs, sections and arranging. Changing size MUST keep the selected song and the search.

#### Scenario: Expand
- **WHEN** the user selects a song, searches the library and expands the journey
- **THEN** the same song is selected and the same results are listed

### Requirement: Find the next song
With a song selected in the journey, the library MUST be able to show only songs that are similar in intensity, more intense, or calmer than it, and MUST mark songs whose key is the same or blends. These MUST narrow a search when there is one. Without a search they MUST cover every song not already in the journey.

#### Scenario: Calmer, without a search
- **WHEN** the user selects a song and chooses Calmer with an empty search
- **THEN** every listed song has a lower overall intensity and none is in the journey, with the best key matches first

#### Scenario: Calmer, within a search
- **WHEN** the user has searched for "flowing and ethereal" and chooses Calmer
- **THEN** only results of that search that are calmer are listed

#### Scenario: Nothing fits
- **WHEN** no song fits
- **THEN** the app says so

### Requirement: Sort within sections
The user MUST be able to sort by title, tag, intensity, key or length, in either direction. Sorting MUST keep every song in its section.

#### Scenario: Sort by intensity
- **WHEN** the user sorts a journey of three sections by intensity
- **THEN** each section is in order of intensity, and no song changes section

### Requirement: Undo
The user MUST be able to undo changes to a journey made since the app was opened, one at a time.

#### Scenario: Undo a sort
- **WHEN** the user sorts a journey and then undoes it
- **THEN** every song is back where it was

### Requirement: Send to the home library
The user MUST be able to send a journey to the home library as a new playlist with its songs in order, as a change that waits for approval. Sections are not sent. Songs no longer in the home MUST be left out and named.

#### Scenario: Send
- **WHEN** the user sends a journey of 14 songs and approves the change
- **THEN** the home has a new playlist with the journey's name and those songs in order

### Requirement: Called sets
Every place the user reads in the app MUST call a journey a "set". The word "journey" MUST NOT appear in the app. Journeys saved before the rename MUST open as sets with the same songs, sections and order.

#### Scenario: Existing journey
- **WHEN** the user saved the journey "Sunday Wave" before updating curria
- **THEN** after updating, Sets lists "Sunday Wave" with the same songs, sections and order

### Requirement: Journey from a playlist
A playlist the user chooses as a journey on import review MUST become a journey with the playlist's name, holding its songs in the playlist's order in one section.

#### Scenario: Set playlist
- **WHEN** the user chooses the playlist `Sunday Wave` of 18 songs as a journey
- **THEN** a journey named Sunday Wave holds those 18 songs in the same order, in one section

### Requirement: Rename and duplicate a set
The set's menu MUST offer Rename, Duplicate and Delete set. Duplicate MUST make a new set with the same sections and songs in the same order, named after the original.

#### Scenario: Duplicate
- **WHEN** the user duplicates "Sunday Wave"
- **THEN** a set "Sunday Wave copy" exists with the same sections and songs, and the original is unchanged

### Requirement: Suggest what comes next
The suggestions panel MUST ask "What comes next?" and let the user choose between songs to follow the selected song and songs to go between it and the next. It MUST show the song or songs it is fitting to, with their key and tempo.

#### Scenario: Between two songs
- **WHEN** the user picks a song that has a song after it and chooses "Between this and next"
- **THEN** both songs are shown, and the suggestions suit both
