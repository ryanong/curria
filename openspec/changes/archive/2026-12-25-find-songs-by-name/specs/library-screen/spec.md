## ADDED Requirements

### Requirement: Choose what a search shows
The search box MUST offer All, Name and Feel, with the number of name matches on Name and of sound results on Feel. Choosing one MUST change only what is shown, not run the search again. The choice MUST be All each time the app opens.

#### Scenario: Name only
- **WHEN** the user searches "sunday drums" and chooses Name
- **THEN** only name matches are listed

#### Scenario: Back to All
- **WHEN** the user chose Feel and reopens the app
- **THEN** All is chosen

### Requirement: Name matches above sound results
With All chosen, the screen MUST list up to five name matches under NAMES, then the sound results under SOUNDS LIKE and the wanted words. When there are more than five name matches, it MUST offer "+N more", which chooses Name. With no name match, the NAMES section MUST NOT be shown. With Name chosen, every name match MUST be listed.

#### Scenario: Seven name matches
- **WHEN** a search has seven name matches and All is chosen
- **THEN** five are listed with "+2 more" under them

#### Scenario: A feel search
- **WHEN** the user searches "warm tribal drums" and no name matches
- **THEN** only SOUNDS LIKE WARM TRIBAL DRUMS is shown

### Requirement: Open a name match
Choosing a song among name matches MUST select it as any listed song is selected. Choosing a set MUST open the set. A set row MUST show its number of songs and length.

#### Scenario: A set
- **WHEN** the user chooses Sunday Wave among name matches
- **THEN** the set Sunday Wave opens

### Requirement: Filters out of the way
The Every song, Untagged and Not in a set filters MUST sit behind one Filters button beside the search box. The filter for every song MUST be named "Every song", apart from All in the search box.

#### Scenario: Untagged
- **WHEN** the user opens Filters and chooses Untagged
- **THEN** both sections list only untagged songs
