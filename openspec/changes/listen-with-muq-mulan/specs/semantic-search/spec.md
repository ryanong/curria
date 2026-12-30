# Spec Delta

## ADDED Requirements

### Requirement: Words the model cannot read
When the listening model cannot read any of a query's wanted words, search MUST give no sound results and say so, rather than rank songs by a meaningless likeness. Name matches MUST still be listed.

#### Scenario: Another script
- **WHEN** the model's text half reads only Latin script and the user searches for a title written in Japanese
- **THEN** songs with that title are name matches, and the app says the words cannot be searched by sound

#### Scenario: Accented words
- **WHEN** the user searches "días de sueño"
- **THEN** songs are ranked by sound as they are for any other query

## MODIFIED Requirements

### Requirement: Natural language query search
Search MUST accept a free-text natural language query, encode it using the listening model's text encoder, and return ranked results by cosine similarity against stored matching embeddings. Ranking MUST default to cosine similarity against the track-level mean embedding. An option to match sections MUST rank instead by the maximum cosine similarity across a track's individual chunk embeddings.

#### Scenario: Semantic search query
- **WHEN** "flowing ethereal piano with no vocals" is searched for
- **THEN** the top-N most semantically similar tracks are returned, ranked by cosine similarity against their mean embeddings, each with its score

#### Scenario: Section-level match
- **WHEN** "tribal drum breakdown" is searched for by section
- **THEN** tracks are ranked by the highest similarity achieved by any single chunk, and the `offset_secs` of the best-matching chunk is returned with each result
