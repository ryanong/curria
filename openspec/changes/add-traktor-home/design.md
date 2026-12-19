# Design

## Context

Homes sit behind the `HomeLibrary` trait (`src/catalog/home/mod.rs`) and are chosen through `HomeLocation` (`location.rs`). Rekordbox writes rows through `rbox`. Traktor keeps its whole library in one XML file, `collection.nml`, and rewrites that file when it quits. The file holds a `COLLECTION` section (tracks, cues, grids, stripes and more) and a `PLAYLISTS` section (a `NODE` tree). Playlists refer to tracks by a location key built from `VOLUME`, `DIR` and `FILE`, for example `Macintosh HD/:Users/:me/:Music/:a.mp3`.

## Goals / Non-Goals

**Goals:**
- A `TraktorHome` that meets the existing trait without changing the trait.
- Writes that cannot damage data Curria does not model.

**Non-Goals:**
- Writing tags, ratings, comments or anything else in `COLLECTION`. The one exception is the `GENRE` attribute of `ENTRY` elements, which `review-import-tags` writes during sync with the same event-copy approach, changing that attribute only.
- Serato, Engine DJ or other homes.
- Supporting Traktor Pro 2 collections. It may work, but it isn't tested.

## Decisions

**Parse with `quick-xml`, not the `traktor` crate or a serde round trip.** The `traktor` crate (0.1.0) can only read, uses the old `xml-rs` parser and has no writer. Reading the file into structs with serde and writing it back would drop or reorder attributes Curria doesn't model. `quick-xml` is MIT licensed and light, so Traktor support is always built in, with no feature flag.

**Splice the playlist subtree.** A write reads the file as events. Bytes before `<PLAYLISTS>` and after `</PLAYLISTS>` are copied as they are. Only the `PLAYLISTS` subtree is parsed into a small tree, changed and written out again. This keeps cues and grids safe without having to understand them.

**Identity is the location key.** `HomeTrackId` is the `PRIMARYKEY` key exactly as Traktor writes it, and `TrackMetadata.path` is the decoded file path. Traktor has no stable content ID, so a file moved in Traktor shows up as a removal plus an addition. The existing path and duplicate matching in sync then handles it, the same way playlist-file homes work.

**Playlist IDs.** A playlist's `HomePlaylistId` is the `UUID` attribute of its `PLAYLIST` element. Folders have no UUID, so their ID is the path of names from the root (`$ROOT/Sets`). New playlists get a fresh v4 UUID. Each `ENTRIES` and `COUNT` attribute along the edited path is recomputed.

**Cloud-only.** Collection entries with no local file (Beatport or Beatsource streaming, where the `LOCATION` volume is a streaming service or the file is missing) are skipped as `CloudOnly`, or as `FileNotFound` when the file is missing.

**Smart playlists.** A `SMARTLIST` node is read as `PlaylistKind::Smart`. Its members are the tracks Traktor caches, if there are any, and otherwise none. It's never a write target, which the shared rule already enforces.

**Running check.** Use the `sysinfo` crate to look for a process named `Traktor` (macOS) or `Traktor.exe` (Windows). Shelling out to `pgrep` would only work on macOS and Linux.

**Atomic replace and backup.** Write to `collection.nml.curria-tmp` in the same directory, fsync it, then rename it over the original. Backups go to `<data_dir>/backups/traktor/collection-<millis>.nml`, and the newest 10 are kept, as with Rekordbox (`BACKUPS_KEPT`).

**Locating the installed collection.** Look in `~/Documents/Native Instruments/` for `Traktor <semver>` folders, choose the highest version that holds a `collection.nml`, and store that path. Updating Traktor creates a new folder. The user re-chooses the home to follow it, and Curria doesn't switch on its own.

**Batching.** Each trait write call does a full read, splice and replace. That's fine for current batch sizes, which are under a few hundred songs. If it turns out to be slow, cache the parsed tree for the length of a batch.

## Risks / Trade-offs

- [Traktor rejects a file we wrote] → Integration tests round-trip a real fixture collection, and a manual check opens the result in Traktor. Each batch keeps a backup.
- [The user edits in Traktor between our read and write] → Writing is blocked while Traktor runs, and each write rereads the file, so nothing changes in between.
- [Path keys use `/:` separators and Mac volume names] → Encoding and decoding live in one module, with unit tests for macOS and Windows (`C:`) forms.
- [A new Traktor version changes the format] → Refuse to write when the `NML VERSION` is not one we've tested. Reading still works.
