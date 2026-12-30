# semantic-search Specification

## Purpose

Define how a natural-language query is matched against stored song embeddings:
the two ranking modes (track-level mean and per-section), the filters and result
presentation offered, and the in-memory latency budget the 10k-track scale must
meet.

## Requirements

### Requirement: Natural language query search
Search MUST accept a free-text natural language query, encode it using the listening model's text encoder, and return ranked results by cosine similarity against stored matching embeddings. Ranking MUST default to cosine similarity against the track-level mean embedding. An option to match sections MUST rank instead by the maximum cosine similarity across a track's individual chunk embeddings.

#### Scenario: Semantic search query
- **WHEN** "flowing ethereal piano with no vocals" is searched for
- **THEN** the top-N most semantically similar tracks are returned, ranked by cosine similarity against their mean embeddings, each with its score

#### Scenario: Section-level match
- **WHEN** "tribal drum breakdown" is searched for by section
- **THEN** tracks are ranked by the highest similarity achieved by any single chunk, and the `offset_secs` of the best-matching chunk is returned with each result

### Requirement: Configurable result count
Search MUST accept a limit on how many results are returned.

#### Scenario: Custom result count
- **WHEN** "dark techno" is searched for with a limit of 25
- **THEN** up to 25 results are returned

### Requirement: Label filter
Search MUST accept a label that restricts results to tracks that belong to a label, fully or partly: tracks whose row for the label has fit ≥ 3, or is a `suggested` row with no fit. Rows with fit ≤ 2 MUST NOT match. Results MUST show which tracks belong only partly. When the label names a sound tag, ignoring case, results MUST be restricted to the tracks that have that sound tag.

#### Scenario: Search within label
- **WHEN** "sparse and meditative" is searched for within stillness
- **THEN** only tracks with a stillness fit of 3, 4 or 5, or an unrated stillness suggestion, are searched, ranked by cosine similarity to the query

#### Scenario: Partly shown as partly
- **WHEN** a track with stillness fit 3 is in the results of a search within stillness
- **THEN** it is shown as partly stillness

#### Scenario: Rejected track excluded
- **WHEN** a track's stillness row has fit 1 and "quiet" is searched for within stillness
- **THEN** the track is not in the results

#### Scenario: Search within a sound tag
- **WHEN** "tribal drums" is a saved sound tag and "warm and slow" is searched for within it
- **THEN** only tracks that have the tribal drums sound tag are searched

### Requirement: Metadata filter
Search MUST accept optional filters over computed audio features: tempo (a BPM range), Camelot key, least dynamics, and whether there is a pulse. Filters MUST operate on computed values rather than tag-derived values, so that filter semantics are uniform across every track in the library, except that a tempo the user set MUST be used in place of the computed one. Tracks whose relevant computed feature is undefined MUST be excluded from results for that filter rather than matched against a substituted value.

#### Scenario: BPM-filtered search
- **WHEN** "energetic driving" is searched for between 120 and 135 BPM
- **THEN** every track in the library is considered using its computed tempo, not only tracks that carry a BPM tag

#### Scenario: Pulseless tracks excluded from tempo filters
- **WHEN** a tempo filter is applied to a library containing tracks with no detectable pulse
- **THEN** those tracks are excluded from the filtered results and are not matched against a fabricated tempo

#### Scenario: Harmonic mixing filter
- **WHEN** "warm melodic" is searched for in Camelot key 8A
- **THEN** only tracks whose computed key maps to that Camelot value are returned

#### Scenario: Pulse presence filter
- **WHEN** "sparse texture" is searched for among tracks without a pulse
- **THEN** only tracks with low `beat_confidence` are returned

#### Scenario: Tempo set by the user
- **WHEN** a track was measured at 142 BPM, the user set it to 71, and a search asks for 65 to 75 BPM
- **THEN** the track is considered

### Requirement: All-embeddings in-memory search
For the 10k-track scale, cosine similarity MUST be computed in-memory by loading embeddings from SQLite at query time. Mean-pool ranking MUST load only track-level mean embeddings. Section-level ranking MUST load per-chunk embeddings. No external vector database is required.

#### Scenario: Sub-second search latency
- **WHEN** a search query is run against a 10k-track library
- **THEN** results are returned in under 1 second on modern hardware

#### Scenario: Section search latency
- **WHEN** a search by section is run against a 10k-track library with up to 16 chunks per track
- **THEN** results are returned in under 2 seconds on modern hardware

### Requirement: Unwanted terms in a query
A query MUST accept unwanted terms, each a word or double-quoted phrase directly preceded by a minus, where the minus is at the start of the query or follows whitespace. Unwanted terms MUST NOT be part of the text encoded for the wanted words. A minus anywhere else MUST be treated as ordinary text. A query without unwanted terms MUST produce the same ranking and scores as before this requirement.

#### Scenario: Unwanted word
- **WHEN** the query is `flowing and ethereal -vocals`
- **THEN** the wanted text is "flowing and ethereal" and "vocals" is unwanted

#### Scenario: Unwanted phrase
- **WHEN** the query is `warm piano -"male voice"`
- **THEN** "male voice" is one unwanted term

#### Scenario: Hyphenated word
- **WHEN** the query is `lo-fi beats`
- **THEN** it has no unwanted terms and is encoded as written

#### Scenario: Query starts with an unwanted term
- **WHEN** the query is `-vocals flowing` with a limit of 5
- **THEN** "vocals" is unwanted, and the limit still applies

### Requirement: Unwanted sounds rank lower
An unwanted term that is not a tag name MUST lower the rank of tracks in proportion to their similarity to it, relative to the rest of the library. It MUST NOT remove tracks from the results. Its strength MUST NOT depend on the other filters in use. When matching sections, similarity to the unwanted term MUST be judged on the whole track. The displayed score MUST remain the similarity to the wanted words.

#### Scenario: Similar match with an unwanted sound
- **WHEN** two tracks match the wanted words equally and one is more similar to the unwanted term
- **THEN** that track ranks below the other

#### Scenario: Filters do not change the strength
- **WHEN** the same query with an unwanted sound is run with and without a filter
- **THEN** the tracks in both results appear in the same relative order

#### Scenario: Only unwanted sounds
- **WHEN** the query is `-vocals`
- **THEN** tracks are ordered from least to most similar to "vocals", with no similarity score displayed

### Requirement: Unwanted tags are excluded
An unwanted term that equals a tag name, ignoring case, MUST exclude every track whose fit for that tag is 4 or 5. Tracks with only an unrated suggestion for the tag MUST stay. An unwanted term that equals a saved sound tag's name, ignoring case, MUST exclude every track that has that sound tag. A query whose only terms are unwanted tags MUST fail with a message asking for a description of the wanted sound.

#### Scenario: Exclude a tag
- **WHEN** the query is `slow warm piano -still` and the library has a STILL tag
- **THEN** no track with a STILL fit of 4 or 5 is in the results

#### Scenario: Suggestion does not exclude
- **WHEN** a track has only an unrated STILL suggestion
- **THEN** it can still appear in the results

#### Scenario: Nothing to rank by
- **WHEN** the query is `-STILL`
- **THEN** search fails and asks for a description of the wanted sound

#### Scenario: Exclude a sound tag
- **WHEN** "tribal drums" is a saved sound tag and the query is `deep and warm -"tribal drums"`
- **THEN** no track with the tribal drums sound tag is in the results

#### Scenario: Unsaved vocabulary term stays a sound
- **WHEN** "piano" is in the vocabulary but not saved as a sound tag, and the query contains `-piano`
- **THEN** tracks like piano rank lower and none are removed

### Requirement: Interpretation of unwanted terms is reported
Search MUST report, for each unwanted term, whether it excluded a tag or lowered a sound, so that a client can show it.

#### Scenario: Both kinds reported
- **WHEN** the query is `ethereal -vocals -STILL`
- **THEN** the report says that tracks like "vocals" rank lower and that tracks tagged STILL are excluded

### Requirement: Show what was looked for and left out
Above the results, the screen MUST show what the search left out, and say what leaving out did to name matches and to sound results.

#### Scenario: Leaving out vocals
- **WHEN** the user searches "warm tribal drums -vocal"
- **THEN** "no vocal" is shown, saying names with "vocal" are left out and songs with vocals rank lower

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

### Requirement: Songs with the searched tag come first
When the whole of the wanted words equals the name of a personal tag or a saved sound tag, ignoring case, the results MUST list the songs with that tag before all others. For a personal tag, songs with a fit of 4 or 5 MUST come first, then songs with a fit of 3. An unrated suggestion or a fit of 1 or 2 MUST NOT bring a song forward. Within each group, songs MUST keep the order they would have without this requirement. The displayed score MUST remain the similarity to the wanted words.

#### Scenario: A personal tag
- **WHEN** the user searches "still" and has a STILL tag
- **THEN** songs with a STILL fit of 4 or 5 come first, then those with a fit of 3, then the other songs by similarity

#### Scenario: A sound tag
- **WHEN** "piano" is a saved sound tag, switched on by hand for a song that sounds little like it, and the user searches "piano"
- **THEN** that song comes before every song without the piano sound tag

#### Scenario: With an unwanted sound
- **WHEN** the user searches "still -vocals"
- **THEN** STILL songs come first, those most like vocals ranking lower among them

#### Scenario: A tag's name within a description
- **WHEN** the user searches "still water at night"
- **THEN** songs are ranked by similarity alone

### Requirement: Words the model cannot read
When the listening model cannot read any of a query's wanted words, search MUST give no sound results and say so, rather than rank songs by a meaningless likeness. Name matches MUST still be listed.

#### Scenario: Another script
- **WHEN** the model's text half reads only Latin script and the user searches for a title written in Japanese
- **THEN** songs with that title are name matches, and the app says the words cannot be searched by sound

#### Scenario: Accented words
- **WHEN** the user searches "días de sueño"
- **THEN** songs are ranked by sound as they are for any other query
