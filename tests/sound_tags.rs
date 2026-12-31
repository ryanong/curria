//! Sound tags: a song has one when the listening model finds it alike enough to the
//! user's phrase. Term embeddings are stood in for, so these run without the models.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use curria::catalog::genre_write_queue::GenreWriteQueue;
use curria::catalog::home::file_genre::{read_file_genre, write_file_genre};
use curria::catalog::{Fit, TrackId, TrackMetadata};
use curria::embedding::VERSION;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::sound_tags::usable_name::UnusableName;
use curria::{Config, Library, Listener, MembershipChange, NoProgress, Progress, TrackOrder};

/// Each term points along its own axis.
fn encode(text: &str) -> Result<Vec<f32>> {
    Ok(match text {
        "tribal drums" => vec![1.0, 0.0, 0.0],
        "piano" => vec![0.0, 1.0, 0.0],
        _ => vec![0.0, 0.0, 1.0],
    })
}

/// Save `term` with its line at a likeness of 0.5.
fn save(library: &Library, term: &str) -> MembershipChange {
    library
        .sound_tags()
        .save(term, 0.5, &encode(term).unwrap())
        .unwrap()
}

fn add_song(library: &Library, name: &str, embedding: [f32; 3]) -> TrackId {
    let id = add_unheard_song(library, name);
    hear(library, id, embedding);
    id
}

fn add_unheard_song(library: &Library, name: &str) -> TrackId {
    let metadata = TrackMetadata {
        path: format!("/music/{name}.mp3"),
        title: Some(name.to_string()),
        ..Default::default()
    };
    library.catalog().upsert_track(&metadata).unwrap()
}

fn hear(library: &Library, id: TrackId, embedding: [f32; 3]) {
    let chunks = vec![ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding: embedding.to_vec(),
        tagging: Vec::new(),
    }];
    library
        .embeddings()
        .write(id, &TrackEmbedding::from_chunks(chunks), VERSION)
        .unwrap();
}

#[test]
fn a_saved_sound_tag_is_on_its_songs_at_once() {
    let library = Library::in_memory().unwrap();
    let drummed = add_song(&library, "drummed", [0.9, 0.0, 0.436]);
    add_song(&library, "quiet", [0.0, 0.0, 1.0]);
    let sound_tags = library.sound_tags();

    let change = save(&library, "tribal drums");

    assert_eq!(change.term, "tribal drums");
    assert_eq!(change.joined, BTreeSet::from([drummed]));
    assert_eq!(
        sound_tags.members("tribal drums").unwrap(),
        BTreeSet::from([drummed])
    );
}

#[test]
fn a_sound_tag_is_never_a_training_example() {
    let library = Library::in_memory().unwrap();
    add_song(&library, "drummed", [1.0, 0.0, 0.0]);
    save(&library, "tribal drums");

    let training_set = library.labels().training_set(None).unwrap();

    assert!(training_set.is_empty());
    assert!(
        library
            .labels()
            .labels_in_creation_order()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_song_switched_off_stays_off_when_heard_again_above_the_threshold() {
    let library = Library::in_memory().unwrap();
    let waltz = add_song(&library, "Farewell Waltz", [0.9, 0.0, 0.436]);
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");

    sound_tags.switch("tribal drums", waltz, false).unwrap();
    hear(&library, waltz, [1.0, 0.0, 0.0]);
    sound_tags.refresh().unwrap();

    assert!(sound_tags.members("tribal drums").unwrap().is_empty());
}

#[test]
fn a_song_switched_on_below_the_threshold_keeps_the_sound() {
    let library = Library::in_memory().unwrap();
    let quiet = add_song(&library, "quiet", [0.1, 0.0, 0.995]);
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");

    sound_tags.switch("tribal drums", quiet, true).unwrap();
    hear(&library, quiet, [0.0, 0.0, 1.0]);

    assert_eq!(
        sound_tags.members("tribal drums").unwrap(),
        BTreeSet::from([quiet])
    );
}

#[test]
fn removing_a_sound_tag_says_which_songs_had_it() {
    let library = Library::in_memory().unwrap();
    let keys = add_song(&library, "keys", [0.0, 1.0, 0.0]);
    let sound_tags = library.sound_tags();
    save(&library, "piano");

    let change = sound_tags.remove("piano").unwrap();

    assert_eq!(change.left, BTreeSet::from([keys]));
    assert!(sound_tags.saved().unwrap().is_empty());
}

fn temp_db_path(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("curria-sound-tags-{name}-{unique}.db"))
}

#[test]
fn removing_a_sound_tag_waits_for_another_connection_to_finish_writing() {
    let path = temp_db_path("remove-waits");
    let library = Library::open_with(&path, Config::default()).unwrap();
    save(&library, "piano");
    let writer = Library::open_with(&path, Config::default()).unwrap();
    writer.db().conn().execute_batch("BEGIN IMMEDIATE").unwrap();
    add_unheard_song(&writer, "new");

    let finish_writing = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        writer.db().conn().execute_batch("COMMIT").unwrap();
    });
    let removed = library.sound_tags().remove("piano");
    finish_writing.join().unwrap();

    assert!(removed.is_ok(), "{removed:?}");
}

/// A song whose file is a copy of the tone fixture, with `genre` as its genre.
fn add_song_with_file(library: &Library, name: &str, genre: &str, embedding: [f32; 3]) -> PathBuf {
    let (id, file) = add_unheard_song_with_file(library, name, genre);
    hear(library, id, embedding);
    file
}

fn song_file_waiting_to_be_heard(library: &Library, name: &str, genre: &str) -> PathBuf {
    add_unheard_song_with_file(library, name, genre).1
}

fn add_unheard_song_with_file(library: &Library, name: &str, genre: &str) -> (TrackId, PathBuf) {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("curria-sound-tags-{unique}-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{name}.mp3"));
    std::fs::copy("tests/fixtures/audio/tone.mp3", &file).unwrap();
    write_file_genre(&file, genre).unwrap();
    let metadata = TrackMetadata {
        path: file.to_string_lossy().into_owned(),
        title: Some(name.to_string()),
        ..Default::default()
    };
    let id = library.catalog().upsert_track(&metadata).unwrap();
    (id, file)
}

#[test]
fn a_saved_sound_tag_is_written_to_its_songs_genre() {
    let library = Library::in_memory().unwrap();
    let file = add_song_with_file(&library, "keys", "Ambient", [0.0, 1.0, 0.0]);
    save(&library, "piano");

    library.rewrite_genres().run_queued().unwrap();

    assert_eq!(read_file_genre(&file).as_deref(), Some("Ambient; piano"));
}

#[test]
fn removing_a_sound_tag_removes_it_from_the_genre_it_was_written_to() {
    let library = Library::in_memory().unwrap();
    let file = add_song_with_file(&library, "keys", "Ambient", [0.0, 1.0, 0.0]);
    let sound_tags = library.sound_tags();
    save(&library, "piano");
    library.rewrite_genres().run_queued().unwrap();

    sound_tags.remove("piano").unwrap();
    library.rewrite_genres().run_queued().unwrap();

    assert_eq!(read_file_genre(&file).as_deref(), Some("Ambient"));
}

/// Hears each waiting song as pure tribal drums, without opening its file.
struct DrumEar<'a>(&'a Library);

impl Listener for DrumEar<'_> {
    fn waiting(&self) -> Result<BTreeSet<TrackId>> {
        let unheard = self.0.embeddings().tracks_needing_embeddings(VERSION)?;
        Ok(unheard.into_iter().map(|source| source.id).collect())
    }

    fn listen(&self, _progress: &dyn Progress) -> Result<Vec<curria::UnreadableSong>> {
        for track in self.waiting()? {
            hear(self.0, track, [1.0, 0.0, 0.0]);
        }
        Ok(Vec::new())
    }
}

#[test]
fn a_new_song_has_a_saved_sound_tag_once_it_is_heard() {
    let library = Library::in_memory().unwrap();
    save(&library, "tribal drums");
    let new_song = add_unheard_song(&library, "new");

    let report = library
        .update()
        .with_listener(DrumEar(&library))
        .run(&NoProgress)
        .unwrap();

    assert_eq!(
        report.sound_tag_changes[0].joined,
        BTreeSet::from([new_song])
    );
    assert!(
        library
            .sound_tags()
            .members("tribal drums")
            .unwrap()
            .contains(&new_song)
    );
}

#[test]
fn a_personal_tag_cannot_take_a_sound_tags_name() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "drummed", [1.0, 0.0, 0.0]);
    save(&library, "tribal drums");

    let error = library
        .labels()
        .assign(song, "Tribal Drums", Fit::ASSIGNED)
        .unwrap_err();

    assert!(error.to_string().contains("taken"), "{error}");
}

#[test]
fn a_songs_saved_sound_tags_are_listed_most_alike_first() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "keys", [0.3, 0.954, 0.0]);
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");
    save(&library, "piano");

    let sounds = sound_tags.of_song(song).unwrap();

    let listed: Vec<_> = sounds
        .iter()
        .map(|s| (s.term.as_str(), s.has_sound))
        .collect();
    assert_eq!(listed, [("piano", true), ("tribal drums", false)]);
}

#[test]
fn a_sound_switched_off_for_a_song_is_not_on_it() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "keys", [0.0, 1.0, 0.0]);
    let sound_tags = library.sound_tags();
    save(&library, "piano");
    sound_tags.switch("piano", song, false).unwrap();

    let sounds = sound_tags.of_song(song).unwrap();

    assert!(!sounds[0].has_sound);
}

#[test]
fn a_sound_tag_follows_its_songs_files_from_save_through_a_new_song_to_removal() {
    let library = Library::in_memory().unwrap();
    let old = add_song_with_file(&library, "old", "Tribal", [1.0, 0.0, 0.0]);
    save(&library, "tribal drums");
    library.rewrite_genres().run_queued().unwrap();
    let new = song_file_waiting_to_be_heard(&library, "new", "Tribal");

    library
        .update()
        .with_listener(DrumEar(&library))
        .run(&NoProgress)
        .unwrap();
    library.rewrite_genres().run_queued().unwrap();
    let saved_genres = (read_file_genre(&old), read_file_genre(&new));
    library.sound_tags().remove("tribal drums").unwrap();
    library.rewrite_genres().run_queued().unwrap();

    assert_eq!(
        saved_genres,
        (
            Some("Tribal; tribal drums".into()),
            Some("Tribal; tribal drums".into())
        )
    );
    assert_eq!(
        (read_file_genre(&old), read_file_genre(&new)),
        (Some("Tribal".into()), Some("Tribal".into()))
    );
}

#[test]
fn a_search_hit_lists_the_saved_sound_tags_it_has() {
    let library = Library::in_memory().unwrap();
    add_song(&library, "drummed", [0.9, 0.0, 0.436]);
    save(&library, "tribal drums");
    save(&library, "piano");

    let report = library
        .search()
        .run_with_encoding(
            &encode,
            "drums",
            10,
            &curria::search::SearchFilters::default(),
            curria::search::RankMode::MeanPool,
        )
        .unwrap();

    let curria::SearchOutcome::Ranked(hits) = report.outcome else {
        panic!("expected ranked hits");
    };
    assert_eq!(hits[0].sound_tags, ["tribal drums"]);
}

#[test]
fn a_sound_given_and_taken_back_follows_the_songs_likeness_again() {
    let library = Library::in_memory().unwrap();
    let quiet = add_song(&library, "quiet", [0.1, 0.0, 0.995]);
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");
    let given = sound_tags.give("tribal drums", quiet).unwrap().unwrap();

    sound_tags
        .take_back("tribal drums", quiet, given.switch_before)
        .unwrap();

    assert_eq!(given.change.joined, BTreeSet::from([quiet]));
    assert!(sound_tags.members("tribal drums").unwrap().is_empty());
    hear(&library, quiet, [1.0, 0.0, 0.0]);
    assert_eq!(
        sound_tags.members("tribal drums").unwrap(),
        BTreeSet::from([quiet])
    );
}

#[test]
fn a_song_switched_off_is_off_again_when_a_given_sound_is_taken_back() {
    let library = Library::in_memory().unwrap();
    let waltz = add_song(&library, "Farewell Waltz", [1.0, 0.0, 0.0]);
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");
    sound_tags.switch("tribal drums", waltz, false).unwrap();
    let given = sound_tags.give("tribal drums", waltz).unwrap().unwrap();

    sound_tags
        .take_back("tribal drums", waltz, given.switch_before)
        .unwrap();

    assert!(sound_tags.members("tribal drums").unwrap().is_empty());
}

#[test]
fn a_song_that_has_the_sound_is_not_given_it_again() {
    let library = Library::in_memory().unwrap();
    let drummed = add_song(&library, "drummed", [1.0, 0.0, 0.0]);
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");

    let given = sound_tags.give("tribal drums", drummed).unwrap();

    assert_eq!(given, None);
    assert!(!sound_tags.songs("tribal drums").unwrap()[0].switched);
}

#[test]
fn a_given_sound_switched_off_since_is_not_taken_back() {
    let library = Library::in_memory().unwrap();
    let drummed = add_song(&library, "quiet", [0.0, 0.0, 1.0]);
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");
    sound_tags.give("tribal drums", drummed).unwrap();
    sound_tags.switch("tribal drums", drummed, false).unwrap();

    let change = sound_tags.take_back("tribal drums", drummed, None).unwrap();

    assert_eq!(change, None);
    assert!(sound_tags.songs("tribal drums").unwrap()[0].switched);
}

#[test]
fn a_song_not_heard_yet_can_be_given_a_sound() {
    let library = Library::in_memory().unwrap();
    let new_song = add_unheard_song(&library, "new");
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");

    sound_tags.give("tribal drums", new_song).unwrap();

    assert_eq!(
        sound_tags.members("tribal drums").unwrap(),
        BTreeSet::from([new_song])
    );
    assert!(sound_tags.of_song(new_song).unwrap()[0].has_sound);
}

#[test]
fn a_song_not_heard_yet_stays_listed_when_switched_off() {
    let library = Library::in_memory().unwrap();
    let new_song = add_unheard_song(&library, "new");
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");
    sound_tags.give("tribal drums", new_song).unwrap();

    sound_tags.switch("tribal drums", new_song, false).unwrap();

    let songs = sound_tags.songs("tribal drums").unwrap();
    assert_eq!(songs[0].track_id, new_song);
    assert!(!songs[0].has_sound);
    assert!(!sound_tags.of_song(new_song).unwrap()[0].has_sound);
    assert!(sound_tags.members("tribal drums").unwrap().is_empty());
}

// ── Songs that just miss ────────────────────────────────────────────────

fn ids(songs: &[curria::SoundSong]) -> Vec<TrackId> {
    songs.iter().map(|song| song.track_id).collect()
}

#[test]
fn near_misses_are_the_songs_below_the_threshold_most_alike_first() {
    let library = Library::in_memory().unwrap();
    add_song(&library, "drummed", [0.9, 0.0, 0.436]);
    let far = add_song(&library, "far", [0.1, 0.0, 0.995]);
    let near = add_song(&library, "near", [0.4, 0.0, 0.917]);
    add_unheard_song(&library, "unheard");

    save(&library, "tribal drums");

    let songs = library
        .sound_tags()
        .near_misses("tribal drums", 20)
        .unwrap();

    assert_eq!(ids(&songs), [near, far]);
    assert!((songs[0].likeness - 0.4).abs() < 0.01);
}

#[test]
fn no_more_near_misses_are_listed_than_the_limit() {
    let library = Library::in_memory().unwrap();
    add_song(&library, "far", [0.1, 0.0, 0.995]);
    let near = add_song(&library, "near", [0.4, 0.0, 0.917]);

    save(&library, "tribal drums");

    let songs = library.sound_tags().near_misses("tribal drums", 1).unwrap();

    assert_eq!(ids(&songs), [near]);
}

#[test]
fn a_song_switched_by_hand_is_not_a_near_miss() {
    let library = Library::in_memory().unwrap();
    let on = add_song(&library, "on", [0.4, 0.0, 0.917]);
    let off = add_song(&library, "off", [0.3, 0.0, 0.954]);
    let unswitched = add_song(&library, "unswitched", [0.2, 0.0, 0.98]);
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");
    sound_tags.switch("tribal drums", on, true).unwrap();
    sound_tags.switch("tribal drums", off, false).unwrap();

    let songs = sound_tags.near_misses("tribal drums", 20).unwrap();

    assert_eq!(ids(&songs), [unswitched]);
}

fn add_copy(library: &Library, folder: &str, title: &str, embedding: [f32; 3]) -> TrackId {
    let metadata = TrackMetadata {
        path: format!("/{folder}/{title}.mp3"),
        title: Some(title.to_string()),
        ..Default::default()
    };
    let id = library.catalog().upsert_track(&metadata).unwrap();
    hear(library, id, embedding);
    id
}

#[test]
fn two_copies_of_a_near_miss_are_listed_once_as_the_most_alike() {
    let library = Library::in_memory().unwrap();
    add_copy(&library, "old", "Vernal", [0.3, 0.0, 0.954]);
    let nearest = add_copy(&library, "new", "Vernal", [0.4, 0.0, 0.917]);

    save(&library, "tribal drums");

    let songs = library
        .sound_tags()
        .near_misses("tribal drums", 20)
        .unwrap();

    assert_eq!(ids(&songs), [nearest]);
}

#[test]
fn a_near_miss_with_a_switched_copy_is_not_listed() {
    let library = Library::in_memory().unwrap();
    let switched = add_copy(&library, "old", "Vernal", [0.3, 0.0, 0.954]);
    add_copy(&library, "new", "Vernal", [0.4, 0.0, 0.917]);
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");
    sound_tags.switch("tribal drums", switched, false).unwrap();

    let songs = sound_tags.near_misses("tribal drums", 20).unwrap();

    assert!(songs.is_empty());
}

#[test]
fn a_song_follows_its_likeness_again_once_its_switch_is_cleared() {
    let library = Library::in_memory().unwrap();
    let quiet = add_song(&library, "quiet", [0.1, 0.0, 0.995]);
    let sound_tags = library.sound_tags();
    save(&library, "tribal drums");
    sound_tags.switch("tribal drums", quiet, true).unwrap();

    let change = sound_tags.clear_switch("tribal drums", quiet).unwrap();

    assert_eq!(change.left, BTreeSet::from([quiet]));
    assert!(sound_tags.members("tribal drums").unwrap().is_empty());
    assert_eq!(
        ids(&sound_tags.near_misses("tribal drums", 20).unwrap()),
        [quiet]
    );
}

#[test]
fn clearing_a_switch_writes_the_songs_genre_again() {
    let library = Library::in_memory().unwrap();
    let (song, file) = add_unheard_song_with_file(&library, "quiet", "Ambient");
    hear(&library, song, [0.0, 0.0, 1.0]);
    let sound_tags = library.sound_tags();
    save(&library, "piano");
    sound_tags.switch("piano", song, true).unwrap();
    library.rewrite_genres().run_queued().unwrap();

    sound_tags.clear_switch("piano", song).unwrap();
    library.rewrite_genres().run_queued().unwrap();

    assert_eq!(read_file_genre(&file).as_deref(), Some("Ambient"));
}

fn listed_sound_tags(library: &Library, song: TrackId) -> Vec<String> {
    let songs = library.list_tracks().run(None, TrackOrder::Id).unwrap();
    let listed = songs.into_iter().find(|listed| listed.track.id() == song);
    listed.unwrap().sound_tags
}

#[test]
fn a_song_is_listed_with_the_sound_tags_it_has() {
    let library = Library::in_memory().unwrap();
    let both = add_song(&library, "both", [0.7, 0.7, 0.14]);
    let neither = add_song(&library, "neither", [0.0, 0.0, 1.0]);

    save(&library, "tribal drums");
    save(&library, "piano");

    assert_eq!(listed_sound_tags(&library, both), ["piano", "tribal drums"]);
    assert!(listed_sound_tags(&library, neither).is_empty());
}

#[test]
fn a_song_is_listed_with_a_sound_tag_switched_on_by_hand() {
    let library = Library::in_memory().unwrap();
    let quiet = add_song(&library, "quiet", [0.0, 0.0, 1.0]);
    let sound_tags = library.sound_tags();
    save(&library, "piano");

    sound_tags.switch("piano", quiet, true).unwrap();

    assert_eq!(listed_sound_tags(&library, quiet), ["piano"]);
}

#[test]
fn a_song_is_listed_without_a_sound_tag_switched_off_by_hand() {
    let library = Library::in_memory().unwrap();
    let keys = add_song(&library, "keys", [0.0, 1.0, 0.0]);
    let sound_tags = library.sound_tags();
    save(&library, "piano");

    sound_tags.switch("piano", keys, false).unwrap();

    assert!(listed_sound_tags(&library, keys).is_empty());
}

// ── Counting ────────────────────────────────────────────────────────────

#[test]
fn a_sound_tag_counts_the_songs_at_or_above_its_line() {
    let library = Library::in_memory().unwrap();
    add_song(&library, "above", [0.8, 0.6, 0.0]);
    add_song(&library, "at", [0.5, 0.0, 0.866]);
    add_song(&library, "below", [0.4, 0.0, 0.917]);
    save(&library, "tribal drums");

    let counts = library.sound_tags().counts().unwrap();

    assert_eq!(counts[0].term, "tribal drums");
    assert_eq!(counts[0].songs, 2);
}

// ── Moving the line ─────────────────────────────────────────────────────

fn queued(library: &Library) -> BTreeSet<TrackId> {
    let queue = GenreWriteQueue::new(library.db().conn());
    queue.all().unwrap().into_iter().collect()
}

fn forget_queued(library: &Library) {
    let queue = GenreWriteQueue::new(library.db().conn());
    for track in queue.all().unwrap() {
        queue.done(track).unwrap();
    }
}

#[test]
fn songs_join_when_the_line_moves_down() {
    let library = Library::in_memory().unwrap();
    let close = add_song(&library, "close", [0.9, 0.0, 0.436]);
    let far = add_song(&library, "far", [0.4, 0.0, 0.917]);
    save(&library, "tribal drums");

    let change = library.sound_tags().move_line("tribal drums", 0.3).unwrap();

    assert_eq!(change.joined, BTreeSet::from([far]));
    assert_eq!(
        library.sound_tags().members("tribal drums").unwrap(),
        BTreeSet::from([close, far])
    );
}

#[test]
fn songs_leave_when_the_line_moves_up() {
    let library = Library::in_memory().unwrap();
    let close = add_song(&library, "close", [0.9, 0.0, 0.436]);
    let near = add_song(&library, "near", [0.6, 0.0, 0.8]);
    save(&library, "tribal drums");

    let change = library.sound_tags().move_line("tribal drums", 0.8).unwrap();

    assert_eq!(change.left, BTreeSet::from([near]));
    assert_eq!(
        library.sound_tags().members("tribal drums").unwrap(),
        BTreeSet::from([close])
    );
}

#[test]
fn songs_switched_by_hand_stay_so_when_the_line_moves_past_them() {
    let library = Library::in_memory().unwrap();
    let off = add_song(&library, "off", [0.4, 0.0, 0.917]);
    let on = add_song(&library, "on", [0.6, 0.0, 0.8]);
    save(&library, "tribal drums");
    let sound_tags = library.sound_tags();
    sound_tags.switch("tribal drums", off, false).unwrap();
    sound_tags.switch("tribal drums", on, true).unwrap();

    sound_tags.move_line("tribal drums", 0.3).unwrap();
    let moved_down = sound_tags.members("tribal drums").unwrap();
    sound_tags.move_line("tribal drums", 0.9).unwrap();
    let moved_up = sound_tags.members("tribal drums").unwrap();

    assert_eq!(moved_down, BTreeSet::from([on]));
    assert_eq!(moved_up, BTreeSet::from([on]));
}

#[test]
fn moving_the_line_queues_a_genre_write_for_only_the_songs_that_changed() {
    let library = Library::in_memory().unwrap();
    add_song(&library, "close", [0.9, 0.0, 0.436]);
    let near = add_song(&library, "near", [0.6, 0.0, 0.8]);
    add_song(&library, "far", [0.1, 0.0, 0.995]);
    save(&library, "tribal drums");
    forget_queued(&library);

    library.sound_tags().move_line("tribal drums", 0.8).unwrap();

    assert_eq!(queued(&library), BTreeSet::from([near]));
}

/// The suggestion "tribal drums" ships with its line at 0.14.
#[test]
fn a_saved_suggestion_keeps_its_own_line_whatever_ships() {
    let library = Library::in_memory().unwrap();
    let close = add_song(&library, "close", [0.9, 0.0, 0.436]);
    add_song(&library, "above the shipped line", [0.4, 0.0, 0.917]);
    save(&library, "tribal drums");

    let changes = library.sound_tags().refresh().unwrap();

    assert!(changes.is_empty());
    assert_eq!(
        library.sound_tags().members("tribal drums").unwrap(),
        BTreeSet::from([close])
    );
}

// ── Names ───────────────────────────────────────────────────────────────

fn why_not_saved(library: &Library, name: &str) -> UnusableName {
    let error = library
        .sound_tags()
        .save(name, 0.5, &encode(name).unwrap())
        .unwrap_err();
    assert!(library.sound_tags().saved().unwrap().is_empty());
    error.downcast().unwrap()
}

#[test]
fn a_name_taken_by_a_personal_tag_is_not_saved() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "keys", [0.0, 1.0, 0.0]);
    library
        .labels()
        .assign(song, "Piano", Fit::ASSIGNED)
        .unwrap();

    let reason = why_not_saved(&library, "piano");

    assert_eq!(reason, UnusableName::PersonalTag("Piano".into()));
}

#[test]
fn a_name_with_a_genre_separator_is_not_saved() {
    let library = Library::in_memory().unwrap();

    for name in ["warm, slow piano", "drum; bass", "drum/bass"] {
        assert_eq!(why_not_saved(&library, name), UnusableName::Separator);
    }
}

#[test]
fn a_genre_the_user_typed_survives_an_attempt_to_make_a_sound_tag_of_its_name() {
    let library = Library::in_memory().unwrap();
    let file = add_song_with_file(&library, "party", "House; Party", [0.0, 1.0, 0.0]);
    let id = library
        .catalog()
        .track_id_at(&file.to_string_lossy())
        .unwrap()
        .unwrap();
    library.catalog().set_genre(id, "House; Party").unwrap();

    let reason = why_not_saved(&library, "house");
    library.rewrite_genres().run(&[id]).unwrap();

    assert_eq!(reason, UnusableName::Genre("House".into()));
    assert_eq!(read_file_genre(&file).as_deref(), Some("House; Party"));
}

#[test]
fn a_removed_sound_tag_can_be_made_again_before_its_name_has_left_the_files() {
    let library = Library::in_memory().unwrap();
    add_song_with_file(&library, "keys", "Ambient", [0.0, 1.0, 0.0]);
    save(&library, "piano");
    library.rewrite_genres().run_queued().unwrap();
    library.sound_tags().remove("piano").unwrap();

    save(&library, "piano");

    assert_eq!(library.sound_tags().saved().unwrap(), ["piano"]);
}

#[test]
fn a_saved_phrase_is_not_saved_again_in_other_capitals() {
    let library = Library::in_memory().unwrap();
    save(&library, "piano");

    let error = library
        .sound_tags()
        .save("Piano", 0.5, &encode("piano").unwrap())
        .unwrap_err();

    assert!(error.to_string().contains("already"), "{error}");
    assert_eq!(library.sound_tags().saved().unwrap(), ["piano"]);
}
