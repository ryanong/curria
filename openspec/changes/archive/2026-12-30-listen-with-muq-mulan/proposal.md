# Proposal

## Why

Curria listens with two models: CLAP for search, sound tags and similar songs, and MuQ for personal tags. One model, MuQ-MuLan, matched or beat them in a trial on the user's library, most of all for LYRICAL and for finding similar songs. Curria has no users yet, so the switch is made outright: nothing supports libraries, vectors or trained models from before it.

## What Changes

- **MuQ-MuLan replaces both CLAP and MuQ.** One pass over each 10-second window gives a vector for matching (search, sound tags, similar songs) and one for personal tags.
- The same 29 sound tags stay, each with a threshold vetted again by ear.
- Both vectors are kept for every window, not only as an average per song, so later tests need no re-listening.
- Search text is read by the model's text half, trimmed to Latin-script text if that leaves its results unchanged.
- The app downloads one model in place of two.
- The first task converts the model and measures it in the app. If it is too slow there, or differs from the original, the change stops before anything else is touched.

Search is not expected to get better: in a blind test of 17 searches the user preferred MuQ-MuLan for 5 and CLAP for 3, with 9 ties.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `audio-ingestion`: one model and one version, two vectors per window, and the same tolerance for all vectors
- `model-files`: the one model's download and credits
- `semantic-search`: queries read by the new model's text half
- `sound-tags`: membership by likeness under the new model
- `taxonomy-training`: the classifier's inputs, baseline and layout check
- `track-classification`: the vectors a song needs to be classified

## Impact

- **Code:** `src/embedding` (encoders, ingest, repositories, model files), `src/search`, `src/sound_tags`, `src/modeling`, `src/song_identity`, `src/song_tempo`, and the GUI's search worker and model screens. `scripts/export_muq.py` gives way to an export of MuQ-MuLan.
- **Database:** one migration recreates the vector tables, empty, with a tagging vector per window, and drops `muq_track_embeddings`.
- **Download:** about 2.65 GB, or roughly 2 GB trimmed, against about 1.5 GB today.
- **Licence:** MuQ-MuLan's weights are CC BY-NC 4.0. Search and sound tags, which used Apache-2.0 CLAP, become non-commercial too.
- **The user's time:** about an hour of listening to set sound tag thresholds.
- **Not included:** "Like this set", which follows as its own change, new sound tags, and any change to which parts of a song are listened to.
