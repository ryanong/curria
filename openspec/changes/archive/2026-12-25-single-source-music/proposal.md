# Proposal

## Why

Curria reads songs from one home plus watched folders, but writes only to the home. In this library 1,011 of 1,015 songs come from a watched folder that Music has never held, so sets and BPMs sent to Music reach almost nothing. Music is meant to be the source of truth: songs should be imported there, with curria reading only from it, and the work already done on folder songs (tags, sets, analysis) must survive the move.

## What Changes

- **BREAKING** Remove watched folders. A curria library reads one source: its home.
- Songs the home no longer holds stay hidden with everything they carry, as today's "absent" songs do.
- Recognise the same song when it appears in the home under a new identity, by an audio fingerprint taken during analysis, confirmed by length and listening likeness. A hidden song that matches a new home track becomes that track and keeps its tags, set places, sound tags and analysis. Matches that are not clear stay hidden and are reported.
- At startup, a background job deletes hidden songs' analysis and listening results that are at an older version than the current one, instead of measuring hidden songs again.
- Importing files into Music is left to Music (drag in, or File > Import); curria then reads them on its next update.

## Capabilities

### New Capabilities
<!-- none -->

### Modified Capabilities
- `library-sync`: one source only; songs matched across identities by fingerprint; stale results of hidden songs cleaned up; watched-folder requirements removed.
- `sources-screen`: watched folders removed from Sources.
- `audio-analysis`: analysis also takes an audio fingerprint of each song.

## Impact

- Depends on `add-watched-folders-and-match-sources` being archived first, so its requirements exist to be removed.
- `src/catalog/watched_folders.rs` and its GUI on Sources are removed; sync reads only the home.
- New dependency: `rusty-chromaprint` (MIT), pure Rust.
- Schema: a fingerprint per song; analysis version bump, so every song is analyzed once more.
- `src/catalog/sync_library.rs`: matching step after a read; `src/updating/`: a startup cleanup job.
- The duplicate finder may use the fingerprint later; not in this change.
