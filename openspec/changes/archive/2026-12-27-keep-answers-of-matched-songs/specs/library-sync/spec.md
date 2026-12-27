# Spec Delta

## ADDED Requirements

### Requirement: Answers given to the new track kept
When a hidden track is matched with a new one, it MUST take over the personal tags the user rated, the set places and the sound tag switches of the new track, except where it has its own. A suggested tag MUST give way to a rating.

#### Scenario: Tagged before it was matched
- **WHEN** the user tags the new track, adds it to a set, and it is then matched with a hidden song
- **THEN** the song has that tag and that place in the set, beside what it kept

#### Scenario: Both copies rated for one tag
- **WHEN** the hidden song is rated 5 for a tag and the new track 2, and they are matched
- **THEN** the song keeps the 5

## MODIFIED Requirements

### Requirement: Stale results of hidden songs cleaned up
At startup, the app MUST start a background job that deletes the analysis, intensity and listening results of hidden tracks that are at an older version than the current one. It MUST keep their fingerprints and mean listening embeddings at any version, so they can still be matched. The job MUST NOT touch shown tracks, tags, set places or sound tags, and MUST NOT hold up the app.

#### Scenario: Analysis version raised
- **WHEN** the analysis version has gone up and a hidden track has features at the old version
- **THEN** after startup its features and intensity are deleted, and its tags remain

#### Scenario: Results still current
- **WHEN** a hidden track's embeddings are at the current listening version
- **THEN** the job keeps them

#### Scenario: Listening version raised
- **WHEN** the listening version has gone up, and a song hidden before that returns as a new track
- **THEN** the two are matched
