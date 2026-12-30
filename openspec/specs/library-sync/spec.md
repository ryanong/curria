# library-sync Specification

## Purpose
Define how Curria syncs with the one home library a DJ chooses (Rekordbox or a
directory of playlist files): the adapter contract every home kind meets, how
tracks are identified and marked absent, and the narrow, backed-up playlist
writes that are the only changes Curria makes to the home. Curria never manages
audio files.

## Requirements

### Requirement: One home library per Curria library
A Curria library MUST have at most one home library, chosen by the user and stored in the Curria database. The home MUST be one of the supported home kinds, identified by its kind and location. Curria MUST read songs only from the home and MUST NOT write to any library other than the home.

#### Scenario: Choosing a home
- **WHEN** the user chooses a Rekordbox home at the default Rekordbox location
- **THEN** the home kind and location are stored, and later syncs read from that Rekordbox library

#### Scenario: Sync without a home
- **WHEN** sync is run with no home chosen
- **THEN** sync fails with an error telling the user to choose a home library first, and the catalog is unchanged

#### Scenario: Sync with only folders
- **WHEN** a library that only watched folders, with no home, is opened and synced
- **THEN** sync asks the user to choose a home library, and the folder songs stay in the catalog, missing, with their tags

#### Scenario: Changing the home
- **WHEN** the user chooses a different home than the stored one
- **THEN** the new home replaces the old one, the next sync re-resolves every track against the new home, and songs it does not hold are missing

### Requirement: Curria never manages audio files
Curria MUST NOT create, move, rename, copy or delete audio files in the home. Every write to the home MUST be one of the narrow playlist writes defined by the home adapter contract, a rewrite of an audio file's genre tag as defined by genre tags, or setting the BPM of a song that has none or still has the one curria wrote, once approved. A genre rewrite MUST change no other tag and no audio data. A BPM write MUST change only the BPM.

#### Scenario: Approving a track into a playlist
- **WHEN** a track is added to a playlist through Curria
- **THEN** only the playlist's membership changes, and the audio file and its location are untouched

#### Scenario: Genre rewrite
- **WHEN** a song gains a tag and its file's genre tag is rewritten
- **THEN** the file keeps its path, name, audio and every other tag

#### Scenario: BPM write
- **WHEN** an approved BPM is written to a song
- **THEN** the song keeps its path, name, audio, genre and every other field

### Requirement: Home adapter contract
Every home kind MUST provide the same operations: read all tracks with their metadata and native home IDs, read the playlist tree (playlists and playlist folders with their parent and kind), add a track to a playlist, create a playlist or playlist folder under a parent, and report write readiness. A home kind that cannot support a write operation MUST report it as unsupported rather than fail partway.

#### Scenario: Reading the playlist tree
- **WHEN** a home's playlist tree is read
- **THEN** every playlist and folder is returned with its name, its parent, whether it is a folder, and whether it is a smart playlist

#### Scenario: Unsupported write
- **WHEN** a write the home kind cannot perform is requested
- **THEN** the request is refused before any change is made, with a reason naming the home kind and the operation

### Requirement: Write readiness reported before writing
Before any write, the home adapter MUST report whether it can write now: ready, blocked with a reason the user can act on, or unsupported. A write requested while blocked MUST be refused without changing the home.

#### Scenario: Rekordbox open
- **WHEN** a write to a Rekordbox home is requested while Rekordbox is running
- **THEN** write readiness reports blocked with the reason "Close Rekordbox", and the write is refused

#### Scenario: Playlist files always writable
- **WHEN** write readiness is requested for a playlist-file home whose playlist directory is writable
- **THEN** it reports ready

### Requirement: Home backed up before writes
Before the first write of a write batch, the adapter MUST back up the home's library database or file, unless the home kind's writes only touch the playlist files being edited. A home whose library cannot be copied safely, such as Apple Music, MUST instead keep a timestamped copy of the membership of every existing playlist before its first change in the batch. Writes MUST NOT proceed if the backup fails.

#### Scenario: Rekordbox backup
- **WHEN** a batch of writes to a Rekordbox home begins
- **THEN** a timestamped copy of `master.db` is written before the first change

#### Scenario: Apple Music playlist backup
- **WHEN** a track is added to the existing Music playlist `Sunday Waves`
- **THEN** before the change, a timestamped file listing the persistent IDs of `Sunday Waves`'s tracks, in order, is written to Curria's backups

#### Scenario: Backup failure
- **WHEN** the backup cannot be written
- **THEN** no write is made and the error names the backup location

### Requirement: Sync reads the home into the catalog
Sync MUST read every track and the playlist tree from the home, and upsert tracks into the catalog. Each synced track MUST record its native home ID alongside its normalized path. Track identity MUST be the native home ID when the home provides one, and the normalized path otherwise.

#### Scenario: First sync
- **WHEN** sync runs against a home with 1,200 tracks
- **THEN** 1,200 tracks exist in the catalog, each with its home ID and path

#### Scenario: File moved in the home
- **WHEN** a track's file is relocated in Rekordbox and sync runs again
- **THEN** the existing catalog track, matched by its Rekordbox content ID, has its path updated, keeping its embeddings and labels, and no duplicate is created

#### Scenario: Re-sync is idempotent
- **WHEN** sync runs twice with no change in the home
- **THEN** the catalog is unchanged by the second run

### Requirement: Sync reflects removals from the home
A track that a sync no longer finds in the home MUST be marked missing rather than deleted, keeping its tags, set places, sound tags and current analysis and listening results. Missing tracks MUST be excluded from lists, training, classification, search and write targets, and MUST NOT be analyzed or listened to. A track that reappears in the home, under its old identity or matched as the same song, MUST be shown again with what it kept, unless the user had hidden it.

#### Scenario: Track removed from the home
- **WHEN** a track is deleted from the home's collection and sync runs
- **THEN** the track is missing and no longer appears in lists or search results

#### Scenario: Track restored
- **WHEN** a missing track is added back to the home and sync runs
- **THEN** it is shown with its earlier embeddings and labels intact

#### Scenario: Restored after the user hid it
- **WHEN** the user hid a song, it then went missing from the home, and it returns
- **THEN** it is in the catalog again and still hidden

### Requirement: Sync report
Sync MUST return a report of tracks added, updated, marked absent and skipped, with the reason for each skip, and the number of playlists read. Sync MUST NOT print.

#### Scenario: Unreadable entries skipped
- **WHEN** a playlist-file home contains a playlist line pointing at a missing file
- **THEN** the line is skipped, the report counts it with the reason "file not found", and the rest of the sync completes

### Requirement: Playlist-file home
A playlist-file home MUST be a music directory plus a playlist directory of `.m3u8` and `.m3u` files. Subdirectories of the playlist directory MUST be read as playlist folders. Track metadata MUST be read from the audio files' tags. Playlist entries MUST resolve relative to the playlist file's directory, and absolute entries MUST be accepted. Writes MUST produce UTF-8 `.m3u8` files, MUST preserve existing `#EXTINF` lines, comments and unknown lines, MUST write entries in the path style the file already uses (relative paths for new files), and MUST re-read the file immediately before appending.

#### Scenario: Relative entries resolve
- **WHEN** `Playlists/flow.m3u8` contains `../Music/track.mp3`
- **THEN** the entry resolves to `Music/track.mp3` under the home root

#### Scenario: Append preserves the file
- **WHEN** a track is added to a playlist file containing `#EXTINF` lines and a comment
- **THEN** the existing lines are unchanged and one entry is appended

#### Scenario: Edited between read and write
- **WHEN** the user edits `flow.m3u8` in another app after Curria's last sync and Curria then adds a track to it
- **THEN** the user's edit is kept and the new track is appended to it

#### Scenario: Playlist folder from subdirectory
- **WHEN** the playlist directory contains `Sets/Friday.m3u8`
- **THEN** the tree holds a folder `Sets` containing the playlist `Friday`

### Requirement: Rekordbox home
A Rekordbox home MUST read and write the Rekordbox 6/7 `master.db` through the `rbox` crate at a pinned version. Writes MUST be limited to adding a track to a playlist, creating playlists and playlist folders, and setting a track's genre once approved. Curria MUST NOT modify any other part of Rekordbox tracks, nor cue points, beat grids, My Tags or analysis files. Writes MUST be refused while Rekordbox is running.

#### Scenario: Rekordbox playlists read
- **WHEN** sync runs against a Rekordbox home
- **THEN** the playlist tree matches Rekordbox's, including folders and smart playlists, and tracks carry their Rekordbox content IDs

#### Scenario: Add to a Rekordbox playlist
- **WHEN** a track is added to a Rekordbox playlist with Rekordbox closed
- **THEN** after reopening Rekordbox, the track appears at the end of that playlist and no other Rekordbox data has changed

### Requirement: Smart playlists are not write targets
Smart playlists MUST be readable and selectable for training, but MUST NOT be targets of add-to-playlist writes.

#### Scenario: Write to a smart playlist
- **WHEN** a track is added to a smart playlist
- **THEN** the write is refused with the reason "smart playlists are rule-based and cannot be added to"

### Requirement: Cloud-only tracks skipped
Tracks the home lists without a local audio file MUST be skipped by sync and counted in the report as cloud-only.

#### Scenario: Streaming track in the home
- **WHEN** the home lists a track that has no local file
- **THEN** it is not added to the catalog and the report counts it as cloud-only

### Requirement: Changes to the home wait for approval
A client MUST be able to queue a change to the home instead of writing it. Queued changes MUST be kept until they are approved or discarded, including after the app is closed. Queuing MUST NOT change the home. Approving MUST check each change against the home as it is then, and MUST follow the same rules on write readiness and backup as any other write. A change that cannot be written MUST stay queued with the reason.

#### Scenario: Nothing written before approval
- **WHEN** a new playlist is queued and the user opens their DJ app
- **THEN** the playlist is not there

#### Scenario: Home busy
- **WHEN** the user approves a change while Rekordbox is running
- **THEN** nothing is written, and the change stays queued with the reason "Close Rekordbox"

#### Scenario: Target gone
- **WHEN** a queued change adds songs to a playlist that has since been deleted in the home
- **THEN** that change stays queued with the reason, and other approved changes are written

### Requirement: Create a playlist with its songs
The home adapter MUST be able to create a playlist together with its songs, in a given order, as one change. A song that is not in the home MUST be left out and reported.

#### Scenario: Songs in order
- **WHEN** a playlist with 14 songs is approved
- **THEN** the home has a new playlist with those 14 songs in the same order

#### Scenario: Song not in the home
- **WHEN** one of the 14 songs is absent from the home
- **THEN** the playlist has the other 13 in order, and the report names the one left out

### Requirement: Genre read from the audio file
On sync, a track's genre MUST be read from its audio file's genre tag, whatever the home kind. The home's own genre value MUST be used only when the file has no genre tag or cannot be read.

#### Scenario: Rekordbox holds an older genre
- **WHEN** a Rekordbox home lists a track's genre as `House` and its file's genre tag is `House; FLOWING`
- **THEN** the track's genre is stored as `House; FLOWING`

### Requirement: Home genre matched to the file on approval
After reading genres from audio files, sync MUST queue each song whose genre in the home's own library differs from its file as a change waiting for approval, and MUST NOT write it. Once approved, the genre MUST be written as the track's genre in Rekordbox or Apple Music, or as the `GENRE` attribute of the track's entry in a Traktor collection. Nothing else in the home MUST change. These writes MUST follow the home's write readiness and backup rules.

#### Scenario: Waiting after sync
- **WHEN** a file's genre is `House; FLOWING`, Rekordbox lists `House`, and sync runs
- **THEN** Rekordbox still lists `House`, and a genre change for the track waits for approval

#### Scenario: Rekordbox closed
- **WHEN** that change is approved with Rekordbox closed
- **THEN** after a backup, Rekordbox lists the track's genre as `House; FLOWING`

#### Scenario: Traktor entry
- **WHEN** a genre change for a Traktor entry is approved with Traktor closed
- **THEN** the entry's `GENRE` matches the file, and every other byte of the collection is unchanged

#### Scenario: Apple Music track
- **WHEN** a genre change for an Apple Music track is approved while writes are ready
- **THEN** Music lists the track's genre as the file's, and no other field of the track has changed

#### Scenario: DJ app open
- **WHEN** a genre change is approved while Rekordbox is running
- **THEN** no genre is written to Rekordbox, and the user is told to close Rekordbox

### Requirement: Traktor home
A Traktor home MUST read and write Traktor's `collection.nml`. Writes MUST be limited to adding a track to a playlist and creating playlists and playlist folders. Curria MUST NOT change the collection's track entries, cue points, beat grids or any other part of the file outside the playlist tree, which MUST survive a write byte for byte. Approved genre writes, defined separately, are the only exception.

#### Scenario: Traktor playlists read
- **WHEN** sync runs against a Traktor home
- **THEN** the playlist tree matches Traktor's, including folders and smart playlists, and each track is identified by its Traktor location key

#### Scenario: Add to a Traktor playlist
- **WHEN** a track is added to a Traktor playlist with Traktor closed
- **THEN** after reopening Traktor, the track appears at the end of that playlist, and every byte of the collection outside the playlist tree is unchanged

#### Scenario: Create a Traktor playlist in a folder
- **WHEN** a playlist `Friday` is created in the Traktor folder `Sets`
- **THEN** after reopening Traktor, `Sets` holds an empty playlist `Friday`

### Requirement: Traktor writes refused while it runs
Writes to a Traktor home MUST be refused while Traktor is running, because Traktor overwrites its collection when it quits.

#### Scenario: Traktor open
- **WHEN** a write to a Traktor home is requested while Traktor is running
- **THEN** write readiness reports blocked with the reason "Close Traktor", and the write is refused

### Requirement: Traktor collection backed up and replaced whole
Before the first write of a batch, a timestamped copy of `collection.nml` MUST be kept. Each write MUST replace the collection whole, so that an interrupted write leaves either the old or the new collection, never a partial file.

#### Scenario: Traktor backup
- **WHEN** a batch of writes to a Traktor home begins
- **THEN** a timestamped copy of `collection.nml` is written before the first change

#### Scenario: Interrupted write
- **WHEN** writing the new collection fails partway
- **THEN** `collection.nml` still holds the collection as it was before the write

### Requirement: Installed Traktor collection found
Choosing the installed Traktor MUST use the `collection.nml` in the newest Traktor version folder. The user MUST also be able to choose a collection at any path.

#### Scenario: Several Traktor versions installed
- **WHEN** both `Traktor 3.10.0` and `Traktor 3.11.1` folders hold a `collection.nml` and the user chooses the installed Traktor
- **THEN** the home is the `Traktor 3.11.1` collection

#### Scenario: No Traktor installed
- **WHEN** the user chooses the installed Traktor and no Traktor collection exists
- **THEN** choosing fails with an error saying no Traktor collection was found, and the stored home is unchanged

### Requirement: Same song recognised under a new identity
After a sync, each new home track MUST be compared with missing tracks. They are the same song when their fingerprints match over at least 90% of the shorter song, their lengths differ by at most 2 seconds, and their listening likeness is at least 0.99. The missing track MUST then take the new track's identity and be shown with what it kept, and the new track MUST be dropped. A fingerprint match that fails another test MUST NOT be matched and MUST be reported as unclear.

#### Scenario: Folder song imported into Music
- **WHEN** a missing song from a removed folder is imported into Music, re-encoded at a lower bitrate, and sync runs
- **THEN** the song is shown as a Music track with its personal tags and set places

#### Scenario: Instrumental is not the vocal version
- **WHEN** a missing vocal version and a new instrumental version match by fingerprint but their listening likeness is 0.95
- **THEN** they are not matched, and the pair is reported as unclear

#### Scenario: Edit is not the extended mix
- **WHEN** a missing extended mix and a new radio edit differ in length by 90 seconds
- **THEN** they are not matched

### Requirement: Copies of the same song paired one to one
Where several missing tracks and several new home tracks are all the same song, each missing track MUST be matched to at most one new track. They MUST be paired by file name first, then in any order, as many as pair up; the rest MUST stay as they are.

#### Scenario: Two copies each side
- **WHEN** two missing copies and two new Music copies of a song match
- **THEN** each missing copy takes one Music copy, and none is left over

#### Scenario: More copies in Music
- **WHEN** one missing copy and two new Music copies match
- **THEN** the missing copy takes one, and the other stays a new song

### Requirement: Stale results of missing songs cleaned up
At startup, the app MUST start a background job that deletes the analysis, intensity and listening results of missing tracks that are at an older version than the current one. It MUST keep their fingerprints and mean listening embeddings at any version, so they can still be matched. The job MUST NOT touch shown tracks, tags, set places or sound tags, and MUST NOT hold up the app.

#### Scenario: Analysis version raised
- **WHEN** the analysis version has gone up and a missing track has features at the old version
- **THEN** after startup its features and intensity are deleted, and its tags remain

#### Scenario: Results still current
- **WHEN** a missing track's embeddings are at the current listening version
- **THEN** the job keeps them

#### Scenario: Listening version raised
- **WHEN** the listening version has gone up, and a song missing before that returns as a new track
- **THEN** the two are matched

### Requirement: Measured BPM written to the home on approval
A client MUST be able to queue, for each song that has no BPM in the home and has a tempo the user set or a measured one, a change that gives the song that BPM, the user's first. Sure tempos and estimates MUST be queued separately. Queuing MUST NOT write anything. Approving MUST set the BPM in the home, as a whole number, only if the song still has no BPM there, or for a correction still has the one curria wrote; a song that has gained another MUST be left alone and reported. The Apple Music home MUST support this write. Other home kinds MUST report it as unsupported.

#### Scenario: Approved
- **WHEN** a change giving Train 84 BPM is approved and Train has no BPM in Music
- **THEN** Train has 84 BPM in Music

#### Scenario: Song gained a BPM meanwhile
- **WHEN** a change giving Train 84 BPM is approved but Train now has 85 BPM in Music
- **THEN** Train keeps 85 and the change is reported as not written

#### Scenario: Unsupported home
- **WHEN** the home is a Traktor collection
- **THEN** no BPM change is queued and the user is told the home cannot take BPMs

### Requirement: Apple Music home
On a Mac, an Apple Music home MUST read the user's live Music library, with no export or path to choose. Writes MUST be limited to adding a track to a playlist, creating playlists and playlist folders, and setting a track's genre, its missing BPM or a BPM curria wrote, once approved. Curria MUST NOT change any other Music data. Each track MUST be identified by its Music persistent ID.

#### Scenario: Apple Music playlists read
- **WHEN** sync runs against an Apple Music home
- **THEN** the playlist tree matches Music's, including folders and smart playlists, and each track carries its persistent ID

#### Scenario: Purchased song read
- **WHEN** the library holds a downloaded iTunes Store purchase stored as an `.m4a` file
- **THEN** sync adds it to the catalog at that file's path

#### Scenario: Add to an existing Apple Music playlist
- **WHEN** a track is added to the user's Music playlist `Sunday Waves` while writes are ready
- **THEN** the track appears at the end of `Sunday Waves` in Music, and no other playlist or track has changed

#### Scenario: Create an Apple Music playlist in a folder
- **WHEN** a playlist `Friday` is created in the Music folder `Sets`
- **THEN** `Sets` holds an empty playlist `Friday` in Music

#### Scenario: Not on a Mac
- **WHEN** the user chooses an Apple Music home on a computer that is not a Mac
- **THEN** the choice is refused with a reason saying Apple Music homes need macOS, and the stored home is unchanged

### Requirement: Apple Music built-in playlists hidden
Playlists that Music makes itself, such as Library, Music, Purchased and Downloaded, MUST NOT appear in the playlist tree, so they can be neither trained on nor written to.

#### Scenario: Built-in playlist
- **WHEN** an Apple Music home is read
- **THEN** no playlist in the tree is Music's own Library, Music or Purchased playlist

### Requirement: Apple Music writes need permission to control Music
Write readiness for an Apple Music home MUST report blocked, with the reason "Allow Curria to control Music in System Settings", while macOS denies Curria control of Music. Reading the library MUST NOT need that permission.

#### Scenario: Permission denied
- **WHEN** a write to an Apple Music home is requested and macOS denies Curria control of Music
- **THEN** write readiness reports blocked with that reason, and the write is refused

#### Scenario: Read without permission
- **WHEN** sync runs against an Apple Music home while macOS denies Curria control of Music
- **THEN** the library is read as usual

### Requirement: Undownloaded purchases explained
A track Music lists without a local file MUST be skipped as cloud-only. For an Apple Music home, the report MUST tell the user to download it in Music to include it.

#### Scenario: Purchase still in iCloud
- **WHEN** an iTunes Store purchase is in the library but not downloaded
- **THEN** it is not added to the catalog, it is counted as cloud-only, and the user is told to download it in Music

### Requirement: Protected files skipped
A track whose local file is copy-protected (DRM) MUST be skipped and reported as protected, not as damaged or missing, whatever the home kind.

#### Scenario: Old protected purchase
- **WHEN** the home lists a track whose file is a DRM-protected `.m4p`
- **THEN** it is not added to the catalog and the report lists it as protected

### Requirement: Answers given to the new track kept
When a missing track is matched with a new one, it MUST take over the personal tags the user rated, the set places and the sound tag switches of the new track, except where it has its own. A suggested tag MUST give way to a rating. The song MUST be hidden if the user hid either of them.

#### Scenario: Tagged before it was matched
- **WHEN** the user tags the new track, adds it to a set, and it is then matched with a missing song
- **THEN** the song has that tag and that place in the set, beside what it kept

#### Scenario: Both copies rated for one tag
- **WHEN** the missing song is rated 5 for a tag and the new track 2, and they are matched
- **THEN** the song keeps the 5

#### Scenario: New copy hidden before it was matched
- **WHEN** the user hides the new track, and it is then matched with a missing song
- **THEN** the song is hidden

### Requirement: Waiting BPM follows the user's tempo
Setting or taking back a song's tempo MUST update a BPM change already waiting for that song, or remove it when the song has no BPM left to offer. It MUST NOT write anything to the home.

#### Scenario: Tempo set while a change waits
- **WHEN** a change giving Train 142 BPM waits for approval and the user sets Train to 71
- **THEN** the waiting change gives Train 71 BPM, and Music is unchanged

### Requirement: A BPM curria wrote can be corrected
When the user sets a tempo for a song whose BPM in the home is still the one curria wrote, a client MUST be able to queue a change that replaces it. A BPM curria did not write MUST NOT be replaced.

#### Scenario: Wrong estimate corrected
- **WHEN** curria wrote 126 to a song, the user sets it to 63, and the change is queued and approved
- **THEN** the song has 63 BPM in Music

#### Scenario: BPM came with the song
- **WHEN** a song's file always said 140 and the user sets it to 70
- **THEN** no change is queued and the song keeps 140 in Music

#### Scenario: Edited in Music since
- **WHEN** curria wrote 126, the user sets 63 in curria, and the song has 64 in Music when the change is approved
- **THEN** the song keeps 64 and the change is reported as not written
