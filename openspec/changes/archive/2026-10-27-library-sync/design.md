## Context

Curria reads DJ libraries one way today. `ImportLibrary` parses a Rekordbox XML, Traktor NML or iTunes XML export, or scans a directory for tags, and upserts `TrackMetadata` keyed by normalized path. Labels arrive through `TrainingLabels::{Csv, Folders}`, which seed `track_labels` rows (`original`, fit 4) and `label_events` (`seed`). Nothing flows back to the DJ's app.

The label model is already graded: `track_labels(track_id, label, provenance, fit 1–5)` plus an append-only `label_events` log that `training_set(as_of)` replays. Fits 4–5 train as positives, 1–2 as negatives, and 3 or unrated never train. That model maps cleanly onto playlists: membership is the positive signal, while Curria-side ratings carry the negatives the DJ's app has no place for.

DJs keep exactly one app as the source of truth. This change makes that app Curria's **home**, read through an adapter, and moves label discovery onto playlists in it.

## Goals / Non-Goals

**Goals:**
- One adapter seam that every home kind implements, with write readiness as a first-class answer, not an error.
- Sync that is idempotent, survives file moves (native IDs), and never loses derived data when tracks leave and return.
- Training playlists as the label source, with membership changes replayable through `label_events`.
- Playlist-file and Rekordbox adapters, complete enough to drive the later suggestion-review and setlist changes.

**Non-Goals:**
- Music.app and Traktor adapters (follow-up changes; the seam is designed for them below).
- Approve/reject UI, writing approvals, setlists (later changes; they call `add_to_playlist` / `create_playlist`).
- Two-way metadata sync: Curria never writes titles, tags, cues, grids, ratings or colors.
- Multiple homes per library, or merging libraries from several apps.

## Decisions

### D1. `HomeLibrary` trait in the catalog context

```
catalog/home/
  mod.rs            HomeLibrary trait, HomeKind, HomeTrack, PlaylistNode, WriteReadiness
  playlist_files.rs PlaylistFileHome
  rekordbox.rs      RekordboxHome (rbox)
```

```rust
trait HomeLibrary {
    fn read_tracks(&self) -> Result<Vec<HomeTrack>>;          // metadata + HomeTrackId + Option<path>
    fn read_playlist_tree(&self) -> Result<Vec<PlaylistNode>>; // id, parent, name, kind (Folder|Playlist|Smart), members
    fn write_readiness(&self) -> WriteReadiness;               // Ready | Blocked(reason) | Unsupported(reason)
    fn add_to_playlist(&mut self, playlist: &HomePlaylistId, track: &HomeTrackId) -> Result<()>;
    fn create_playlist(&mut self, parent: Option<&HomePlaylistId>, name: &str, folder: bool) -> Result<HomePlaylistId>;
}
```

Write methods check `write_readiness` themselves and fail fast. Callers can ask first for UX, but correctness never depends on it. A `WriteToHome` use case wraps a batch: readiness check → backup → writes → report.

*Alternatives*: an enum with a match per operation is simpler for two kinds, but four are planned and each owns distinct preconditions (closed app, open app, permissions). A trait keeps those preconditions inside each adapter ("tell, don't ask").

### D2. Track identity: native ID first, path as fallback

The `tracks` table gains `home_track_id TEXT` and `present_in_home INTEGER NOT NULL DEFAULT 1`, with a unique index on `home_track_id`. Sync matches by `home_track_id`, then by normalized path (first sync of an existing database), and otherwise inserts. Rekordbox uses `DjmdContent.ID`. Playlist files have no native ID, so `home_track_id` is the home-relative normalized path, and a moved file is a removal plus an addition, which is acceptable for that kind.

`CatalogRepository` gets `sync_track(&HomeTrack)`, which updates the path when the ID matches. The path-keyed `upsert_track` stays as the low-level write that `sync_track` and tests use.

### D3. Removals mark tracks absent and never delete them

Deleting a track cascades away its embeddings and fits, which are expensive to rebuild and are the DJ's work. Sync instead sets `present_in_home = 0`. `audio_sources()`, `training_set`, candidate and search queries filter on presence. `remove_track` stays for dedup only.

### D4. Home and training playlists stored in the database

```
home              (id = 1 CHECK, kind TEXT, location TEXT, chosen_at)
training_playlists(label TEXT PRIMARY KEY, home_playlist_id TEXT UNIQUE NOT NULL,
                   orphaned INTEGER DEFAULT 0, linked_at)
playlist_members  (home_playlist_id, home_track_id)  -- last-synced snapshot, for diffing
```

The home describes the data, not the machine, so it lives in the database, not `Config`. `playlist_members` holds the last-synced membership of training playlists only; diffing it against the fresh read gives the added/removed counts the report and staleness flag need.

### D5. Membership changes become label events with a new `sync` source

| Change | `track_labels` | `label_events` |
|---|---|---|
| Joined, no row | insert `original`, fit 4 | `sync`, fit 4 |
| Joined, unrated `suggested` | set fit 4 | `sync`, fit 4 |
| Joined, positive fit | unchanged | none |
| Joined, user negative fit | unchanged, reported as a conflict | none |
| Left, positive fit | fit → NULL | `sync`, fit NULL (withdrawal) |
| Left, negative fit | unchanged | none |

Withdrawal sets the fit to NULL instead of deleting the row, so the row's provenance survives. The event's NULL fit is what lets `training_set(as_of)` reproduce both pre- and post-withdrawal sets. This requires rebuilding `label_events` (SQLite can't alter a CHECK): `fit` becomes nullable and `source` adds `'sync'`. `fits_as_of` gains `AND e.fit IS NOT NULL` on the outer row. `labels_for`'s "reviewed" rule (latest event is `user`) is unchanged, so sync events never count as reviews.

*Alternative*: rate the left track as fit 3 ("borderline", never trains). Rejected because it fabricates a judgment the DJ didn't make, and it would block the track from candidate suggestions forever.

### D6. Playlist-file adapter details

- Root layout: `location` holds a music directory and a playlist directory, defaulting to `<root>/Playlists`.
- Reads `.m3u8` (UTF-8) and `.m3u` (UTF-8 with a Latin-1 fallback). New playlists are `.m3u8`. Appending requires the file to be UTF-8, so every existing byte is kept. A Latin-1 `.m3u` is refused with "re-save it as .m3u8" rather than re-encoded, because rewriting it as a sibling would change the playlist's identity and break a training link.
- Entries keep their line style. New files use paths relative to the playlist file.
- Appends re-read the file, add one line plus `#EXTINF` when the file is extended, and write through a temp file + rename.
- Tags are read with the existing `lofty`-based reader moved out of `import.rs`.
- `write_readiness`: Ready if the playlist directory is writable, otherwise Blocked("Playlist directory is read-only").

### D7. Rekordbox adapter details

- `rbox = "=0.2.0"` (`default-features = false`, `master-db` + `bundled-vendored-openssl`) behind a `rekordbox` cargo feature that is on by default. Curria accepts GPL-3.0 (Q1). The feature exists so a build without OpenSSL/SQLCipher stays possible.
- rbox pins `libsqlite3-sys =0.38` with SQLCipher. Cargo unifies it with rusqlite's, so with the feature on, the whole binary links SQLCipher 4.14 (SQLite 3.51). Curria's own unencrypted database is unaffected (verified in the spike). Upgrading rusqlite is now coupled to rbox's pin.
- `write_readiness` uses rbox's running check: Blocked("Close Rekordbox").
- Backup: copy `master.db` to the location's `backup_dir` (the CLI defaults it to `~/.curria/backups/rekordbox`) as `master-<millis>.db` and keep the last 10.
- Writes go through rbox's `create_playlist_song`, `create_playlist` and `create_playlist_folder` only.
- Smart playlists: `attribute == SmartList` maps to `PlaylistKind::Smart`. `get_playlist_contents` evaluates the rule XML into SQL, so membership is readable and smart playlists are trainable (Q3).
- `CloudLibrarySync` playlists map to `PlaylistKind::Smart`: Rekordbox fills them, so they're readable and trainable but never written. Rows with `rb_local_deleted` set (playlists and content) are skipped.
- Only content that is a library track is read: sampler presets, which Rekordbox installs under `rekordbox/Sampler/` (v7) or `PioneerDJ/Sampler/` (v6), are excluded from `djmdContent`.
- rbox mirrors playlist inserts into `masterPlaylists6.xml` (IDs in hex) but swallows that file's write errors, so the adapter re-reads the XML after a batch and fails loudly when a created playlist is missing from it.
- Rekordbox's own BPM and key go into `TrackMetadata` (tag-derived, so display and validation only).

### D8. Follow-up adapters fit the seam

- **Music.app**: read via `objc2-itunes-library` (persistent IDs, locations, playlist parent IDs, smart and folder flags). Write via ScriptingBridge or `osascript` JXA. `write_readiness` returns Blocked("Open Music") or Blocked("Allow Curria to control Music in System Settings"). Cloud-only tracks have no location and are skipped. macOS only, behind `cfg(target_os = "macos")`.
- **Traktor**: read and write `collection.nml` with the existing quick-xml parser, extended to `PLAYLISTS`. Native ID is `AUDIO_ID` (or volume+dir+file). Blocked("Close Traktor"). Backup the NML.

Neither needs a change to the trait. That's the test of the seam.

### D9. Public API and CLI

Removed from the crate root: `ImportLibrary`, `ImportSource`, `ImportReport`, `TrainingLabels`. Added: `ChooseHome`, `SyncLibrary` → `SyncReport`, `MarkTrainingPlaylist` / `UnmarkTrainingPlaylist`, `ListHomePlaylists`, `WriteToHome`. The `Library` facade gains matching accessors. The CLI changes as follows:

```
curria home set --rekordbox [path] | --playlists <music-dir> [--playlist-dir <dir>]
curria home show
curria sync
curria playlists [--training]
curria train-on <playlist-path> [--as <label>] / curria train-off <label>
curria train            (no --labels / folder argument; trains on stored fits)
```

## Risks / Trade-offs

- [rbox is early (0.2.0) and writes to the DJ's main library] → Pin the exact version, keep the write surface to three calls, back up before every batch, and test against a fixture `master.db` copy, never a live one.
- [rbox is GPL-3.0-only] → Isolate it behind a cargo feature until Q1 is decided. The rest of the change doesn't depend on it.
- [Withdrawing positives on removal can erase a DJ's Curria-side ratings (fit 5)] → The event log keeps them (`as_of` reproduces them), and the sync report lists withdrawals by label. Home-is-truth is the explicit trade.
- [Marking a training playlist whose name matches an existing CSV/folder label stalls until the user decides] → It's surfaced as a structured response (`NeedsDecision { outside: Vec<TrackId> }`), not an error, so CLI and UI can both offer the two choices.
- [Playlist-file homes lose identity when a file moves] → Accepted for that kind. The report shows paired removals and additions, and dedup can later reconcile by hash.
- [The `label_events` rebuild migration on large databases] → Copy-and-swap inside one transaction. It's tested with a database holding events from every existing source.

## Migration Plan

1. The migration adds the `home`, `training_playlists` and `playlist_members` tables and the `tracks.home_track_id`/`present_in_home` columns, and rebuilds `label_events` with a nullable fit and the `sync` source. Existing rows are preserved.
2. Existing databases keep all tracks and fits. On the first sync with a chosen home, tracks match by path and gain `home_track_id`. Unmatched existing tracks are marked absent (reported, not deleted).
3. Labels seeded from CSVs or folders keep training. They're unlinked until the DJ marks a playlist for them (D5 / training-playlists "Linking a label that already has examples").
4. Rollback: the new columns and tables are ignored by older binaries, except the `label_events` rebuild. Taking a backup of the Curria database before migrating (already the migration notice pattern) covers that.

## Open Questions

- ~~Q1. rbox license~~ **Decided**: accept GPL-3.0 for now. Choosing between `GPL-3.0-only` and `-or-later` for Curria's own license and adding the LICENSE file is left to the maintainer.
- ~~Q2. Folder-bucket workflows~~ **Decided**: ship a helper that writes one `.m3u8` per label subdirectory into a playlist-file home's playlist directory (`curria playlists from-folders <dir>`), so existing buckets become training playlists without moving files.
- ~~Q3. Rekordbox smart playlists~~ **Answered by spike**: rbox evaluates smart-list rules, so membership is readable.
- **Spike gap**: the write round trip was verified against rbox's v6/v7 demo fixtures only. Opening the modified database in a real Rekordbox install still has to be checked by hand.
- **Q4. Staleness surface**: is a per-label "changed since training" flag in readiness enough, or should `classify` refuse or warn when the model predates membership changes?
