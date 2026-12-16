## Context

Each job is a use case with its own plan, report and cancellation. `WriteToHome` takes a batch, checks it against the home, backs the home up and writes. A batch cannot add songs to a playlist it creates, because the new playlist's id is only known after it is made.

## Goals / Non-Goals

**Goals:**
- One button that is always safe to press.
- Nothing in the user's DJ library changes without a yes.

**Non-Goals:**
- Updating on a schedule or when files change.
- Removing or reordering songs in a home playlist. The home contract does not allow it.

## Decisions

**The update is a use case in the library crate.** `UpdateLibrary` runs sync, ingest with analysis, training and classification, skipping steps with nothing to do, so the CLI could offer it later. Alternative: the GUI starts one job after another. The order and the rules for skipping would then live in the client.

**Without a home, the update starts at listening to songs.** Sync refuses to run with no home, but songs already in curria can still be brought up to date.

**One missing step does not undo the others.** Each step saves its own work already. If ingest is stopped, what it finished stays, and the next update continues.

**A waiting change is stored as what the user meant.** "Create a playlist called Friday with these songs in this order", not a list of low-level writes. It is checked against the home when approved, because the home may have changed. The new kind of write, a playlist with its songs, is added to `WriteToHome`.

**A written change leaves the list; a failed one stays with its reason.** Writing is done by the job worker, so it never runs at the same time as a sync.

## Risks / Trade-offs

- [A write fails halfway through a long playlist] → The backup is made first, the report says what was written, and the change stays in the list marked as partly written rather than being retried blindly.
- [Rekordbox is usually open when the user is working] → That is why changes wait. The screen says "Close Rekordbox to approve these".
- [Creating an empty playlist at the top of the home goes through the same queue] → One path for all writes is worth the extra click.
