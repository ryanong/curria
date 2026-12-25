## ADDED Requirements

### Requirement: Find songs and sets by name
Search MUST match the query's wanted words against each song's title and artist and each set's name, separately from ranking by sound. A song or set matches only when every wanted word matches a word of its name. Name matches MUST include songs that have no embeddings or features. Matching MUST ignore case, accents and punctuation.

#### Scenario: Name and artist together
- **WHEN** the user searches "sandberg orion"
- **THEN** Orion II by Peter Sandberg is a name match

#### Scenario: Not analysed yet
- **WHEN** a song added today has no embeddings and its title is searched
- **THEN** it is a name match

#### Scenario: Accents and punctuation
- **WHEN** the user searches "olafur" or "acdc"
- **THEN** songs by Ólafur Arnalds or AC/DC are name matches

#### Scenario: Every word must match
- **WHEN** the user searches "calm piano" and a song is titled "Piano Sketch"
- **THEN** it is not a name match

#### Scenario: A set by name
- **WHEN** the user searches "sunday"
- **THEN** the set Sunday Wave is a name match

### Requirement: Names forgive typos
A typed word MUST match a name word that is the same, that it starts, or that is within a typo distance set by the typed word's length: none for 1–3 letters, one for 4–7, two for 8 or more. Swapping two neighbouring letters MUST count as one typo.

#### Scenario: One typo
- **WHEN** the user searches "sisoko"
- **THEN** songs by Ballaké Sissoko are name matches

#### Scenario: Swapped letters
- **WHEN** the user searches "arnlads"
- **THEN** songs by Ólafur Arnalds are name matches

#### Scenario: Short words are exact
- **WHEN** the user searches "dub"
- **THEN** a song titled "Dug" is not a name match

### Requirement: Name matches in order
Name matches MUST be ordered with matches needing no typo first, then by fewer typos. Among matches with as many typos, a title that is exactly the query MUST come first; then words matched in the title MUST come before words matched in the artist, and a match on the title's first word before one on a later word; a set's name counts as a title. A set MUST come before a song that matches equally well.

#### Scenario: Exact before typo
- **WHEN** the user searches "mira" and one song is by Mira and another by Mila
- **THEN** the song by Mira is listed first

#### Scenario: Title before artist
- **WHEN** the user searches "home" and one song is titled "Going Home" and another is by Home Sweet
- **THEN** "Going Home" is listed first

#### Scenario: Exact title first
- **WHEN** the user searches "home" and songs are titled "Home Is" and "Home"
- **THEN** "Home" is listed first

#### Scenario: First word first
- **WHEN** the user searches "home" and songs are titled "Going Home" and "Home Is"
- **THEN** "Home Is" is listed first

### Requirement: Leaving out names
An unwanted term that is not a tag name MUST remove every song or set whose name or artist contains it as a word, ignoring case and accents but forgiving no typo. An unwanted tag and the tag filter MUST remove name matches as they remove sound results.

#### Scenario: Leave out remixes
- **WHEN** the user searches "orion -remix"
- **THEN** Orion II is a name match and Orion II (Remix) is not

#### Scenario: No typo forgiven
- **WHEN** the user searches "drums -mix"
- **THEN** a song by Max is still a name match

#### Scenario: Unwanted tag
- **WHEN** the user searches "drums -STILL"
- **THEN** no name match has STILL with a fit of 4 or 5

## MODIFIED Requirements

### Requirement: Show what was looked for and left out
Above the results, the screen MUST show what the search left out, and say what leaving out did to name matches and to sound results.

#### Scenario: Leaving out vocals
- **WHEN** the user searches "warm tribal drums -vocal"
- **THEN** "no vocal" is shown, saying names with "vocal" are left out and songs with vocals rank lower
