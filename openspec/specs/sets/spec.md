# sets Specification

## Purpose

Let the user build a set, songs in order and in sections, beside their library, see how it rises and falls, and send it to their DJ app.

## Requirements

### Requirement: Keep sets
The user MUST be able to create, name, open and delete sets. Every change MUST be saved without being asked for.

#### Scenario: Reopen the app
- **WHEN** the user moves a song in a set and closes the app
- **THEN** the set opens with the song in its new place

### Requirement: Sections
A set MUST hold its songs in one or more sections that the user can add, name, reorder and remove. Removing a section MUST keep its songs in the set. A set MUST always have at least one section.

#### Scenario: Remove a section
- **WHEN** the user removes Middle from Beginning, Middle and End
- **THEN** its songs are still in the set, in the same order

### Requirement: Arrange by dragging
The user MUST be able to drag a song from the library to any place in the open set or onto any set in the sidebar, drag a song to another place or section, and drag a section to another place. Where it will land MUST be shown while dragging. Everything dragging does MUST also be possible from the keyboard. A song MUST appear at most once in a set.

#### Scenario: From the library
- **WHEN** the user drags a library song between the second and third songs of a section
- **THEN** it becomes the third song of that section

#### Scenario: Already in the set
- **WHEN** the user drags in a song the set already has
- **THEN** the song moves to the new place, and is not added twice

#### Scenario: Dropped elsewhere
- **WHEN** the user lets go of a song outside the set, and not on another set or a tag in the sidebar
- **THEN** no set is changed

#### Scenario: Onto its own entry
- **WHEN** the user drags a song of the open set onto that set in the sidebar
- **THEN** the song keeps its place, and the app says it is already there

### Requirement: See the whole set
The set MUST be shown as one picture of its songs in order, each as wide as it is long, with the height and colour of its intensity, and with its tag marked beneath it. The number of songs and the total length MUST be shown. Selecting a song in the picture MUST select it in the list.

#### Scenario: Long and short song
- **WHEN** a set has a 3-minute and a 6-minute song
- **THEN** the second is twice as wide in the picture

### Requirement: Find the next song
With a song selected in the set, and unless Whole library is chosen, the app MUST suggest songs not already in the set, each with a fit from 0 to 100%, best first, in one of three modes. The modes are "Before this song", "After this song" and "Between this and next". The filters that are on MUST narrow the suggestions, songs whose key is the same or blends MUST be marked, and a search MUST narrow them too.

#### Scenario: After this song
- **WHEN** the user selects Ke Ahi and chooses After this song
- **THEN** the suggestions are ordered by likeness to Ke Ahi, none is in the set

#### Scenario: Before this song
- **WHEN** the user selects Ke Ahi and chooses Before this song
- **THEN** a song that ends like Ke Ahi starts ranks above one that only starts like it

#### Scenario: Between this and next
- **WHEN** Ke Ahi is followed by Odo and the user chooses Between this and next
- **THEN** a song that starts like Ke Ahi ends and ends like Odo starts ranks above one that is only like Ke Ahi

#### Scenario: Last song
- **WHEN** the selected song is the last in the set
- **THEN** Between this and next is unavailable and After this song is used

#### Scenario: Calmer, without a search
- **WHEN** the user selects a song at level 6 and chooses intensity 3 with an empty search
- **THEN** every listed song is at level 3 and none is in the set

#### Scenario: Calmer, within a search
- **WHEN** the user has searched for "flowing and ethereal" and chooses intensity 3
- **THEN** only results of that search at level 3 are listed

#### Scenario: Nothing fits
- **WHEN** no song fits
- **THEN** the app says so

### Requirement: Sort within sections
The user MUST be able to sort by title, tag, intensity, key or length, in either direction. Sorting MUST keep every song in its section.

#### Scenario: Sort by intensity
- **WHEN** the user sorts a set of three sections by intensity
- **THEN** each section is in order of intensity, and no song changes section

### Requirement: Undo
The user MUST be able to undo changes to a set made since the app was opened, one at a time.

#### Scenario: Undo a sort
- **WHEN** the user sorts a set and then undoes it
- **THEN** every song is back where it was

### Requirement: Send to the home library
The user MUST be able to send a set to the home library as a new playlist with its songs in order, as a change that waits for approval. Sections are not sent. Songs no longer in the home MUST be left out and named.

#### Scenario: Send
- **WHEN** the user sends a set of 14 songs and approves the change
- **THEN** the home has a new playlist with the set's name and those songs in order

### Requirement: Called sets
Every place the user reads in the app MUST say "set". The word "journey", what sets were called before, MUST NOT appear in the app. Journeys saved before the rename MUST open as sets with the same songs, sections and order.

#### Scenario: Existing journey
- **WHEN** the user saved the journey "Sunday Wave" before updating curria
- **THEN** after updating, Sets lists "Sunday Wave" with the same songs, sections and order

### Requirement: Set from a playlist
A playlist the user chooses as a set on import review MUST become a set with the playlist's name, holding its songs in the playlist's order in one section.

#### Scenario: Set playlist
- **WHEN** the user chooses the playlist `Sunday Wave` of 18 songs as a set
- **THEN** a set named Sunday Wave holds those 18 songs in the same order, in one section

### Requirement: Rename and duplicate a set
The set's menu MUST offer Rename, Duplicate and Delete set. A set's right-click menu in the sidebar MUST also offer Duplicate, whether or not the set is open. Duplicate MUST make a new set with the same sections and songs in the same order, named after the original, in the same folder, and open it.

#### Scenario: Duplicate
- **WHEN** the user duplicates "Sunday Wave"
- **THEN** a set "Sunday Wave copy" exists with the same sections and songs, and the original is unchanged

#### Scenario: Duplicate from the sidebar
- **WHEN** "Friday" is open and the user right-clicks "Sunday Wave" in the sidebar and chooses Duplicate
- **THEN** "Sunday Wave copy" opens, in the folder "Sunday Wave" is in

### Requirement: Suggest what comes next
On one line above the listed songs, the suggestions panel MUST show what is chosen in a menu that lets the user choose songs to go before the selected song, songs to follow it, songs to go between it and the next, or the whole library. The choices MUST show whether or not a song is selected. The search MUST be at the top of the panel, above this line, and the filters below it. Unless the whole library is chosen, the line MUST name the song or songs the suggestions are fitting to, or ask for one when none is selected.

#### Scenario: Smallest window
- **WHEN** a song is selected in a 960×600 window with an empty search
- **THEN** at least five suggestions are in sight

#### Scenario: Between two songs
- **WHEN** the user picks a song that has a song after it and chooses "Between this and next"
- **THEN** both songs are named, and the suggestions suit both

#### Scenario: No song selected
- **WHEN** a set is open and none of its songs is selected
- **THEN** Before this song, After this song and Whole library can be chosen, and Between this and next is unavailable

### Requirement: Choose an intensity level
The intensity menu MUST list Any, then the levels 1 to 10, saying that 1 is the calmest and 10 the most intense. Any MUST be chosen when a set is opened. The level of the selected song MUST be marked, whichever is chosen. Every level MUST be reachable in the smallest window and with the keyboard.

#### Scenario: Where the selected song is
- **WHEN** the selected song is at level 6 and the user opens the menu
- **THEN** 6 is marked as this song's level

#### Scenario: Selected song not measured
- **WHEN** the selected song has no intensity
- **THEN** no level is marked, and every level can still be chosen

#### Scenario: Another song in the same set
- **WHEN** 7 is chosen and the user selects another song in the set
- **THEN** 7 stays chosen, and the mark moves to the other song's level

#### Scenario: Any to begin with
- **WHEN** 7 is chosen and the user opens another set
- **THEN** Any is chosen, and its suggestions are not narrowed by intensity

#### Scenario: Back to Any
- **WHEN** 7 is chosen and the user chooses Any
- **THEN** the suggestions are no longer narrowed by intensity

### Requirement: What an intensity level lists
The levels MUST split overall intensity evenly between the calmest and the most intense colour, with everything beyond either end in the level at that end. A level MUST list only the songs at it, in order of fit. A song with no intensity MUST NOT be listed while a level is chosen.

#### Scenario: One level
- **WHEN** the user chooses 7
- **THEN** only songs at level 7 are listed, whatever the selected song's level

#### Scenario: Same level, same colour range
- **WHEN** a song's overall intensity is at or past the reddest colour
- **THEN** it is at level 10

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
Pointing at the set picture MUST name the song there, with its artist. It MUST show how much of the set has played on the left of the line under the pointer, and how much is left on its right. Near either end both times MUST stay whole, within the picture and in that order.

#### Scenario: Halfway
- **WHEN** the user points at the middle of a 70-minute set
- **THEN** the app names the song there, with 35 min on the left of the line and 35 min on its right

#### Scenario: At the start
- **WHEN** the user points at the very start of a 70-minute set
- **THEN** 0 min and 70 min can both be read

### Requirement: Name matches beside a set
With a song selected in the set, a search's name matches MUST NOT be narrowed by fit or by being in the set. Each MUST show how it fits the selected song, unless Whole library is chosen. A song already in the set MUST be marked with its place. Sets MUST NOT be listed. Sound results MUST still be narrowed as suggestions are, unless Whole library is chosen.

#### Scenario: A name match that does not fit
- **WHEN** the user chooses intensity 8 and searches "orion", and Orion II is at level 3, calmer than the selected song
- **THEN** Orion II is listed among name matches, shown as calmer

#### Scenario: A name match already in the set
- **WHEN** the user searches "orion" and Orion is song 3 of the set
- **THEN** Orion is listed, marked as in the set at song 3

#### Scenario: No sets beside a set
- **WHEN** the user searches "sunday" beside a set
- **THEN** the set Sunday Wave is not listed

### Requirement: Suggestions only beside an open set
The menu of what to list, and the fit, order and key marks that go with it, MUST appear only beside an open set. Anywhere else, songs MUST be listed as if no song were selected in a set.

#### Scenario: Back to Library
- **WHEN** the user selects a song in a set, chooses intensity 3 and opens Library
- **THEN** Library is not narrowed by intensity and has no menu of what to list

#### Scenario: Back to the set
- **WHEN** the user then opens the set again
- **THEN** its song is still selected, intensity 3 is still chosen and the suggestions are back

### Requirement: Name matches beside a set look like suggestions
Beside a set, a name match MUST use the suggestions' row and columns, including the add button. Its second line MUST say how it fits the selected song, unless Whole library is chosen, and, when it is in the set, its place there.

#### Scenario: Add a name match
- **WHEN** the user searches "orion" beside a set and presses Orion II's add button
- **THEN** Orion II is added to the set as a suggestion would be

#### Scenario: Already in the set
- **WHEN** Orion is song 3 of the set and is a name match
- **THEN** its second line says "in set · song 3" and its button takes it out

### Requirement: Open set follows an update
When an update changes the songs of the open set, the set on screen MUST show the change without being opened again, and MUST stay editable. When the update leaves the set as it was, the selected song and undo MUST be kept.

#### Scenario: A returning song in the open set
- **WHEN** the open set holds the new copy of a missing song, and an update matches the two
- **THEN** the set shows the returning song in that place, and the next edit is saved

#### Scenario: Nothing changed
- **WHEN** an update finishes without changing the open set
- **THEN** the selected song stays selected, and the last edit can still be undone

### Requirement: Whole library beside a set
With Whole library chosen, the selected song MUST NOT affect the songs listed beside the set. The library and searches MUST list the same songs in the same order as on the Library screen with the same filters, including songs already in the set. The filters MUST still show and narrow the list. Fit, key marks and how a song's intensity compares MUST NOT show.

#### Scenario: Search by feel
- **WHEN** Ke Ahi is selected, Whole library is chosen and the user searches for "flowing and ethereal"
- **THEN** the results by feel are those the Library screen gives for that search, in the same order

#### Scenario: Without a search
- **WHEN** Ke Ahi is selected no filter is on and the user chooses Whole library with an empty search
- **THEN** every song in the library is listed, not ordered by likeness to Ke Ahi

#### Scenario: Name match
- **WHEN** Whole library is chosen and the user searches "orion", and Orion is song 3 of the set
- **THEN** Orion is marked as in the set at song 3, without a fit or "calmer"

#### Scenario: With a filter
- **WHEN** Whole library is chosen and the user chooses intensity 3
- **THEN** only songs at level 3 are listed, in the Library's order

### Requirement: Whole library keeps the place in the set
Choosing Whole library MUST keep the set's selected song, and a song added from the list MUST still go after it.

#### Scenario: Add from a search
- **WHEN** the fourth song is selected, Whole library is chosen and the user adds a search result with its add button
- **THEN** the result becomes the fifth song of the same section

### Requirement: Whole library stays chosen
Whole library MUST stay chosen when the user selects another song, opens another set or reopens the app, until they choose another.

#### Scenario: Another song
- **WHEN** Whole library is chosen and the user selects another song in the set
- **THEN** the listed songs do not change

#### Scenario: Reopen the app
- **WHEN** Whole library is chosen and the user reopens the app and opens a set
- **THEN** Whole library is still chosen

#### Scenario: Suggestions again
- **WHEN** the user then selects a song and chooses After this song
- **THEN** the suggestions are ordered by likeness to that song

### Requirement: Add before the selected song
With Before this song chosen, a song added from the list MUST go before the set's selected song, in the same section.

#### Scenario: Add from Before this song
- **WHEN** the fourth song is selected, Before this song is chosen and the user adds a suggestion with its add button
- **THEN** the suggestion becomes the fourth song, and the song that was fourth follows it

### Requirement: Hidden songs in a set
Hiding a song MUST leave it in every set it is in, in its place. The set MUST show it dimmed and marked hidden. It MUST still play with the set, count in its number of songs and length, and be sent to the home with it.

#### Scenario: Hide a song of a set
- **WHEN** Love Song is the third song of Friday and the user hides it
- **THEN** it is still Friday's third song, dimmed and marked hidden, and Friday's length is unchanged

#### Scenario: Send the set
- **WHEN** the user sends Friday to the home and approves the change
- **THEN** the new playlist has Love Song in its place

### Requirement: See how much of the set has played
While a song of the open set is loaded, playing or paused, the set's picture MUST show how much of the set has played on the left of the line where the song is, and how much is left on its right. Near either end both times MUST stay whole and within the picture. While the user points at the picture, these times MUST be hidden, and only those beside the line under the pointer shown.

#### Scenario: Halfway
- **WHEN** a 70-minute set is playing and has reached its middle
- **THEN** the picture shows 35 min on the left of the line and 35 min on its right

#### Scenario: Pointing elsewhere
- **WHEN** a song of the set is playing and the user points at another place in the picture
- **THEN** the times are beside the line under the pointer, and the playing song keeps its line without times

#### Scenario: The pointer leaves
- **WHEN** the pointer leaves the picture
- **THEN** the times are back beside the line where the song is

#### Scenario: A song from outside the set
- **WHEN** the loaded song is not in the open set
- **THEN** the picture shows no line and no times until the user points at it
