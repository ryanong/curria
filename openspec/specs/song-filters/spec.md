# song-filters Specification

## Purpose

Lets the user narrow songs by what matters when mixing, key, tempo, intensity, length and tags, with the same filters in the Library and beside a set.

## Requirements

### Requirement: The same filters in both places
The Library and the panel beside an open set MUST show a row of filters under the search box: Key, BPM, Intensity, Length, Tags and Not in a set. Those that do not fit MUST be under More at the end of the row, never missing. Every choice MUST be reachable in the smallest window and with the keyboard.

#### Scenario: Library
- **WHEN** the user opens the Library in a window of the default size
- **THEN** all six filters show under the search box

#### Scenario: Beside a set
- **WHEN** a set is open in a window of the default size
- **THEN** Key, BPM, Intensity, Tags and More show, and More holds Length and Not in another set

#### Scenario: Smallest window
- **WHEN** a set is open in a 960×600 window
- **THEN** Key, BPM, Intensity and More show uncut, and More also holds Tags

### Requirement: See what is filtered
A filter that is on MUST stand out and show its choice in place of its name. While any filter is on, Clear MUST show and turn all of them off. More MUST stand out while a filter under it is on.

#### Scenario: Two filters
- **WHEN** the user chooses key 8A and BPM 95 to 105
- **THEN** the row reads 8A and 95–105, both standing out, and Clear shows

#### Scenario: Clear
- **WHEN** the user then presses Clear
- **THEN** every song is listed and the row reads Key and BPM again

### Requirement: Filters combine
A song MUST be listed only when it passes every filter that is on. Filters MUST narrow a search's sound results without losing any song that passes, however far down the ranking it is. When no song passes, the app MUST say so and offer to clear the filters.

#### Scenario: Key and BPM
- **WHEN** 8A and 95 to 105 are chosen
- **THEN** a song in 8A at 120 BPM is not listed

#### Scenario: Within a search
- **WHEN** 8A is chosen, the user searches "warm tribal drums", and the only song in 8A is the 400th most alike
- **THEN** that song is listed

#### Scenario: Nothing passes
- **WHEN** no song passes the filters
- **THEN** the app says so and offers to clear them

### Requirement: Library and set filters are apart
Filters chosen in the Library MUST NOT narrow the songs beside a set, nor the other way round. Each MUST be kept while the user visits other areas. Opening another set MUST clear the filters beside it. Reopening the app MUST clear all filters.

#### Scenario: A set opened with a Library filter on
- **WHEN** 8A is chosen in the Library and the user opens a set
- **THEN** the songs beside the set are not narrowed by key, and 8A applies again back in the Library

#### Scenario: Another set
- **WHEN** 8A is chosen beside a set and the user opens another set
- **THEN** no filter is on beside it

### Requirement: Filter by key
The Key menu MUST offer Any key and the 24 keys, ordered round the Camelot wheel and written as chosen in Settings. A key MUST list the songs whose shown key it is, whether measured or read from the file. A song with no key, or one that cannot be read, MUST NOT be listed while a key is chosen.

#### Scenario: Camelot
- **WHEN** Camelot is chosen in Settings and the user opens the Key menu
- **THEN** it lists 1A, 1B, 2A and so on to 12B

#### Scenario: Musical
- **WHEN** Musical is chosen in Settings and the user opens the Key menu
- **THEN** it lists Abm, B, Ebm and so on to E, in the same places

#### Scenario: Both
- **WHEN** Both is chosen in Settings and the user chooses A minor
- **THEN** the menu's choice and the filter both read "8A Am"

#### Scenario: Setting changed
- **WHEN** 8A is chosen and the user changes Settings to Musical
- **THEN** the filter reads Am and lists the same songs

#### Scenario: Key from the file
- **WHEN** a song's key comes from its file as "G#m" and the user chooses 1A
- **THEN** the song is listed

### Requirement: Keys that blend
Beside a set, with a song to fit to, the Key menu MUST mark the keys that blend with that song's and offer "All that blend", which lists the songs whose key is marked as the same or blending. It MUST follow the selected song.

#### Scenario: All that blend
- **WHEN** the selected song is in 8A and the user chooses All that blend
- **THEN** only songs in 7A, 8A, 9A and 8B are listed

#### Scenario: Another song selected
- **WHEN** the user then selects a song in 3A
- **THEN** only songs in 2A, 3A, 4A and 3B are listed

### Requirement: Filter by BPM
The BPM menu MUST offer Any BPM, a lowest and a highest BPM, and "No steady tempo". A range MUST include both its ends, compare the BPM shown, and be open where an end is left empty. A song whose BPM is unknown MUST be listed only with Any BPM. "No steady tempo" MUST list only the songs shown as having none.

#### Scenario: Range
- **WHEN** the user gives 95 to 105
- **THEN** songs at 95, 100 and 105 are listed, and one at 106 is not

#### Scenario: One end
- **WHEN** the user gives only a lowest BPM of 120
- **THEN** every song at 120 or more is listed

#### Scenario: Ends the wrong way round
- **WHEN** the user gives 105 to 95
- **THEN** the same songs are listed as for 95 to 105

#### Scenario: No steady tempo
- **WHEN** the user chooses No steady tempo
- **THEN** only songs shown with ∞ are listed

### Requirement: Half and double time
The BPM menu MUST offer to count half and double time, on to begin with. While on, a song MUST also be listed when half or double its BPM is in the range.

#### Scenario: Half time
- **WHEN** 95 to 105 is chosen with half and double time counted
- **THEN** a song at 50 and one at 200 are listed

#### Scenario: Not counted
- **WHEN** the user turns it off
- **THEN** neither is listed

### Requirement: BPM close to the selected song
Beside a set, with a song to fit to that has a BPM, the BPM menu MUST offer the songs close to it: those within 6% either way. It MUST show the range this makes and follow the selected song.

#### Scenario: Close
- **WHEN** the selected song is at 96 and the user chooses those close to it
- **THEN** the filter reads 90–102 and only songs in that range are listed

#### Scenario: No BPM
- **WHEN** the selected song has no steady tempo
- **THEN** the choice is unavailable

### Requirement: Filters that need a song to fit to
All that blend and close BPM MUST fit both songs in Between this and next. While there is no song to fit to, or it lacks what they compare, they MUST narrow nothing and not show as on, and MUST apply again once there is one.

#### Scenario: Between two songs
- **WHEN** All that blend is chosen between songs in 8A and 9A
- **THEN** only songs whose key is the same as or blends with both are listed

#### Scenario: Whole library
- **WHEN** All that blend is chosen and the user chooses Whole library
- **THEN** songs in every key are listed

### Requirement: Filter by intensity
The Intensity menu MUST list Any, then the levels 1 to 10, saying that 1 is the calmest and 10 the most intense. In the Library no level is marked as the selected song's.

#### Scenario: In the Library
- **WHEN** the user chooses level 7 in the Library
- **THEN** only songs at level 7 are listed

### Requirement: Filter by length
The Length filter MUST offer any length, under 4 minutes, 4 to 7 minutes and over 7 minutes. Exactly 4 and exactly 7 minutes MUST count as 4 to 7. A song with no known length MUST be listed only with any length.

#### Scenario: Edges
- **WHEN** 4 to 7 minutes is chosen
- **THEN** songs of 4:00 and 7:00 are listed, and ones of 3:59 and 7:01 are not

### Requirement: Filter by tags
The Tags menu MUST list the personal tags and the saved sound tags under separate headings. Several MUST be choosable, listing the songs that have all of them, or any of them when the user asks for that; all MUST be the choice to begin with. A song has a personal tag when it belongs fully or partly; a suggestion is not enough. A tag that is renamed MUST stay chosen, and one that is deleted MUST be dropped.

#### Scenario: All of them
- **WHEN** the user chooses FLOWING and the sound tag "piano"
- **THEN** only songs with both are listed

#### Scenario: Any of them
- **WHEN** the user then asks for any of them
- **THEN** songs with either are listed

#### Scenario: Switched off by hand
- **WHEN** "piano" is chosen and the user switched it off for a song
- **THEN** that song is not listed

#### Scenario: Only suggested
- **WHEN** FLOWING is chosen and is only suggested for a song
- **THEN** that song is not listed

### Requirement: No personal tag
The Tags menu MUST offer "No personal tag", which lists songs that have none, fully or partly. Choosing it MUST turn off any personal tag chosen, and choosing a personal tag MUST turn it off. It MUST combine with sound tags as a tag does.

#### Scenario: Untagged piano
- **WHEN** the user chooses No personal tag and "piano"
- **THEN** only songs with the piano sound tag and no personal tag are listed

### Requirement: Not in a set
In the Library, "Not in a set" MUST list only songs in no set. Beside a set it MUST read "Not in another set" and leave out only songs that are in a set other than the open one.

#### Scenario: Beside a set
- **WHEN** Not in another set is chosen and a song is in the set Sunday Wave, which is not open
- **THEN** that song is not suggested

### Requirement: Sort the songs beside a set
Choosing a column heading beside a set MUST sort the songs by it, then the other way round, then return to the usual order, as in the Library. Songs alike in that column MUST keep the usual order. Choosing Fit MUST return to best fit first. Opening another set MUST return to the usual order.

#### Scenario: By BPM
- **WHEN** All that blend is chosen and the user chooses the BPM heading
- **THEN** the blending songs are listed slowest first, and the heading shows it

#### Scenario: Back to best fit
- **WHEN** the user then chooses Fit
- **THEN** the songs are listed best fit first
