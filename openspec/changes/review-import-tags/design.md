# Design

## Context

Genre is stored as one `tracks.genre` string, read from Rekordbox's DB or from file tags (`src/catalog/home/file_tags.rs`, lofty). Labels are written by `src/catalog/label_track.rs` and kept in label history. Today the only home writes are playlist writes in `write_to_home`, which are batched and approved on the Sources screen.

## Goals / Non-Goals

**Goals:**
- One pass after sync that turns the DJ's genres and playlists into tags or journeys.
- Every label change keeps the file genre in step, without the user waiting or approving.

**Non-Goals:**
- iTunes/Apple Music home.
- Writing any tag other than genre, or Rekordbox My Tags.
- Folding spelling variants (`Afro House` vs `Afrohouse`) together.

## Decisions

- **One genre token parser** (split on `;` `,` `/`, trim, case-fold key) used by sync, review and write-back. That way, matching and rewriting can never disagree.
- **Write-back owns only tag-named tokens.** The writer reads the file's current genre, removes tokens matching tags the song no longer has, appends missing tag names, and keeps every other token in order. Alternative: a prefix marker such as `#Flowing`. Rejected because it is visible and ugly in DJ software.
- **Genre writes bypass `write_to_home`.** That path exists for playlists that need approval, a backup and a closed DJ app. Genre writes touch one tag in one file, so they go through a background genre-write queue, keyed by track, that coalesces repeated changes and applies all copies (dedup groups). Failed writes are stored as pending and retried on sync.
- **Label changes are the trigger.** After any label change (teach, review, sound tags, undo), the track is queued for a genre rewrite. Undo needs nothing special: it changes labels, and that triggers a rewrite.
- **The file is the source of truth for genre on sync.** For a Rekordbox home, the file tags reader supplies genre and the DB value is the fallback. This avoids a sync reading a stale DB value and undoing a write.
- **Home genre catches up on sync.** The file is written instantly. The DJ app's database can only be written while the app is closed, so sync copies file genres into the home afterwards, for rows that differ only. Rekordbox: `rbox` `update_content_genre`, inside the existing backup and readiness flow. Traktor: an event-copy pass over `COLLECTION` that rewrites only the `GENRE` attribute of matching `ENTRY` elements, then backup and atomic replace as for playlist writes. This needs `add-traktor-home` landed first. Alternative: Rekordbox My Tags. Deferred, because `rbox` 0.3.2 can only read them.
- **Review state is stored**: an ignored-genres table (keyed by case-folded token) and a playlist review table (home playlist id → tag, journey or ignored). Anything absent from either is pending review.
- **The playlist guess is a pure function** of the smart flag, the name, the parent folder name and the song count, so it can be unit-tested on its own.

## Risks / Trade-offs

- [Writing audio files can corrupt them] → lofty writes only the genre frame. Test round-trips on mp3, m4a, flac, aiff and wav fixtures. Write to a temp copy and rename it over the original.
- [The DJ app shows the old genre until the next sync with it closed] → the sync notice says so.
- [The first review can write thousands of files] → background queue with progress.
- [A tag rename changes many files] → the same queue handles it, because a rename is a label change on every member song.

## Migration Plan

New tables only. The first sync after upgrade re-reads genre from files and offers every genre token and playlist for review. Rollback: drop the new tables. Files already written keep their genre.
