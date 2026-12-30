## MODIFIED Requirements

### Requirement: Search the library
The app MUST let the user enter a free-text query and show ranked semantic search hits. It MUST show what the query looked for and, for each unwanted term, whether it lowered a sound or excluded a tag. Each hit MUST show how alike it is, and the song details MUST give the full reason it matched. Selecting a hit MUST select that track. Once the app is ready to search by sound, it MUST do so after a short pause in typing, and at once on Return, with the same results.

#### Scenario: Search results replace a stale query
- **WHEN** the user types a second query before the first query's results arrive
- **THEN** only the second query's results are shown

#### Scenario: Unwanted term shown
- **WHEN** the user searches "warm tribal drums -vocal"
- **THEN** the app shows it looked for "warm tribal drums" and that songs with vocals rank lower

#### Scenario: Reason per hit
- **WHEN** the user searches "warm drums -vocals", where "tribal drums" and "vocals" are saved sound tags, and the user selects a hit that has "tribal drums"
- **THEN** its row says how alike it is, and the song details say that too, that it has tribal drums and no vocals, and its tempo and key where they are known

#### Scenario: Typing and Return agree
- **WHEN** the user types "sunday drums", waits for the sound results, then presses Return
- **THEN** the same names and sound results are listed

## ADDED Requirements

### Requirement: Search by sound is ready early
When the model files are on the computer, the app MUST get ready to search by sound as it starts, without waiting for a search. When they are missing, it MUST do so once they are downloaded. Typing MUST NOT start a download. Words typed before the app is ready MUST be searched by sound once it is.

#### Scenario: First search
- **WHEN** the app has started with its model files present, and the user makes the first search
- **THEN** the search does not wait for a model to load

#### Scenario: Words typed too early
- **WHEN** the user types "warm drums" while the app is still getting ready
- **THEN** names are listed at once, and the sound results follow without another key

#### Scenario: Models still downloading
- **WHEN** the user types while model files are downloading
- **THEN** names are listed, and the app says to press Return to search by sound
