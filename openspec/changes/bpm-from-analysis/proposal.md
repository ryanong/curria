# Proposal

## Why

829 of 1,015 songs show no BPM, because Music never puts a BPM in purchased, matched or ripped m4a files. Analysis already measures a tempo for most of them, but it reads slow organic songs at double time (70 as 140) about one time in four, so it cannot be shown or written as it is.

## What Changes

- Choose between a tempo and its double with a rule over the song's own tempo range and onsets per beat, checked against the tempos of the songs that sound most like it (CLAP neighbours with a BPM from their file). Replaces the fixed lean towards 120 BPM for this choice.
- Grade each measured tempo: **sure** (rule and neighbours agree, beat confidence at least 0.40), **estimate** (shown, never written), or **none** (no beat found, or the rule and neighbours disagree).
- Where a song's file has no BPM, show its measured tempo, marked as measured, wherever a BPM is shown. A file's BPM always wins.
- A "Write measured BPMs to Music" action queues a change for each sure song whose Music track has no BPM. Nothing is written until the user approves it with the other waiting changes.
- BPMs curria writes are remembered, so they never count as file BPMs when tempo is measured against them or neighbours vote.

## Capabilities

### New Capabilities
- `song-tempo`: the tempo shown for a song, how a measured tempo is chosen and graded, and how it is offered to the home.

### Modified Capabilities
- `library-sync`: the home may be given a BPM for a song that has none, through a waiting change, on the Apple Music home.
- `settings-screen`: the Library section offers to write measured BPMs to Music.

## Impact

- `src/features/`: octave choice and grading over the stored tempo candidates, beat confidence and track embeddings. No new analysis pass is needed: it runs on what is stored.
- `src/catalog/`: a `SetBpm` waiting change and a record of written BPMs; the Apple Music home sets a track's BPM through JavaScript for Automation. Other home kinds refuse it for now.
- Schema: a migration for the record of written BPMs and the graded tempo.
- `curria-gui/`: song lists, song details and the compare bar show the measured tempo marked; Settings gains the write action.
- The tempo agreement report must leave written BPMs out of its reference set.
