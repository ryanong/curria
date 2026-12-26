# Design

## Context

- Sources today: one home plus watched folders (`src/catalog/watched_folders.rs`, ids `folder:<path>`). On this library 1,011 of 1,015 songs are folder songs; Music holds 90 tracks, 4 of them known to curria.
- Absent songs already exist: `tracks.present_in_home = 0`, excluded from lists, training, search and writes; updates plan work only for present songs.
- Every song has a whole-file SHA-256 (`tracks.file_hash`) and a CLAP mean embedding.

### Spike results (2026-12-25, `rusty-chromaprint` 0.3, preset test2)

| Pair | Covered | Score (0 same, 32 unrelated) |
|---|---|---|
| song / 96 kbps AAC re-encode | 100% | 0.3 |
| song / WAV | 100% | 1.4 |
| song / first 7 s cut | 100% | 1.7 |
| song / 64 kbps AAC re-encode | 100% | 0.6 |
| identical copies | 100% | 0.0 |
| different songs (3 pairs) | 0% | 8.9 to 32 |
| **instrumental / vocal version** | **96%** | **2.5** |

- Fingerprinting: 0.2 to 0.4 s a song from file; about 10 KB compressed; a comparison takes about 0.2 ms.
- Chromaprint follows harmony and rhythm, so an instrumental and its vocal version look like one recording.
- CLAP likeness on this library: identical audio 1.0; same song with different bytes (tags differ, 10 pairs, which SHA-256 misses) at least 0.9992; instrumental or remix versions at most 0.975; unrelated songs of one style up to 0.954.
- CLAP likeness of re-encodes (task 1.1): WAV 0.9986 to 0.9989, 256 kbps AAC 0.9998, but 96 kbps AAC 0.9495 and 64 kbps AAC 0.9006, as low as an instrumental against its vocal version (0.9453). Low-bitrate copies therefore fail the 0.99 test and are reported as unclear. Accepted: imports into Music copy files byte for byte, and the user does not keep low-bitrate copies.

## Goals / Non-Goals

**Goals:**
- One source per library, with folder songs carried into Music without losing tags or sets.
- A reliable "same recording" test.

**Non-Goals:**
- Curria importing files into Music. The user imports with Music.
- Using the fingerprint in the duplicate finder or a discrepancy screen (later).
- Matching edits, remixes or instrumentals to their originals.

## Decisions

### Same song = fingerprint, length and CLAP together
Fingerprint score at most 2.0 over at least 90% of the shorter song, length within 2 s, CLAP likeness at least 0.99. The fingerprint proves the same recording; length rejects edits; CLAP rejects instrumental and vocal versions, which the fingerprint cannot tell apart.
- *Alternatives*: SHA-256 alone misses re-tagged copies; artist and title mixes up versions; CLAP alone calls different songs of one style alike.

### Compare only within 2 s of length
Candidates are hidden songs within 2 s of a new track's length, so a sync compares a handful of pairs rather than a million.

### Fingerprint taken in the analysis pass
The pass already decodes each song; the fingerprinter consumes the same samples. Stored compressed in its own table with the analysis version. The analysis version goes up, so every song is analyzed once more.

### Matching moves the identity, not the data
A matched hidden track takes the new track's home id and is shown; the new row, which has nothing yet, is deleted. Tags, set places, sound tags and analysis stay on the old row, so nothing is copied. New tracks are matched before they are planned for analysis, so they are not measured twice. They need their own fingerprint to compare, so matching runs after the analysis step for new tracks, and a new track that matched has its fresh results deleted with the row.

### Unclear pairs reported, not resolved
Fingerprint matches that fail length or CLAP are listed in the sync report. A later discrepancy screen can offer to resolve them.

### Startup cleanup
A background job at launch deletes `audio_features`, `intensity_curves`, `embeddings`, `track_embeddings` and MuQ rows of hidden tracks below the current versions. It never deletes tracks, tags or set rows.

### Watched folders removed
The folder code, its table rows and its part of Sources go. Existing folder songs become hidden on the first sync after upgrade, which is what lets them match once imported into Music.

## Risks / Trade-offs

- [A low-bitrate copy (96 kbps or less) of a hidden song is not matched] → it is reported as unclear, never merged wrongly; accepted, as such copies are not expected.
- [Removing watched folders hides almost the whole library until the user imports it into Music] → Sources says so on upgrade and names how many songs were hidden; nothing is deleted.
- [Fingerprint match on a song that only shares a long intro] → coverage of 90% of the shorter song and the length test.
- [Music edits a file's tags after import] → no effect: fingerprint and CLAP follow the audio.

## Migration Plan

1. Archive `add-watched-folders-and-match-sources`.
2. Ship: folder songs are hidden on the first sync, which hides every song the home does not hold; the analysis bump fingerprints shown songs. Hidden songs are never analyzed, so the one existing library's folder songs were fingerprinted once by hand before this; no code does it, as no one else uses the app. Likewise, where Music kept one of two folder copies, the hidden copy's tags were copied by hand onto the shown one (13 tags on 16 songs).
3. User imports the folder into Music and updates: new tracks are analyzed, fingerprinted and matched.
Rollback: hidden songs keep everything; restoring watched folders would show them again.

## Open Questions

- Whether the first-launch offer of "a folder" should become Music; settled when Sources is reworked.
