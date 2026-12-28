//! Adding a song to a set or tag from wherever it is listed, and taking that
//! back, from what the user does to what the library keeps.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria::catalog::{TrackId, TrackMetadata};
use curria::sets::SetId;
use curria::{AddedSong, Library, SongTarget};
use curria_gui::state::{Answer, Area, LibraryState, Notice, answer_for};
use support::{TAG, library_of, open, state_on};

const SOUND: &str = "piano";

struct App {
    state: LibraryState,
    events: flume::Receiver<curria_gui::workers::Event>,
    path: PathBuf,
}

impl App {
    /// A library with "Love Song", the sets "My set" and "Friday", of which
    /// Friday is open, and the saved sound tag "piano", which no song has.
    fn new(name: &str) -> Self {
        let path = library_of(name, &["Love Song"]);
        let library = open(&path);
        library.create_set("My set", None).unwrap();
        library.create_set("Friday", None).unwrap();
        save_sound_unlike_every_song(&library);
        let (state, events) = state_on(&path);
        let mut app = Self {
            state,
            events,
            path,
        };
        app.state.load_library();
        app.until(|state| state.set_panel().set().is_some() && !state.tracks().is_empty());
        app
    }

    fn until(&mut self, reached: impl Fn(&LibraryState) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !reached(&self.state) {
            let event = self
                .events
                .recv_deadline(deadline)
                .expect("the app never got there");
            self.state.apply(event);
        }
    }

    /// The next message the user is shown, but for those about the genres of
    /// the made-up songs, which have no files.
    fn next_notice(&mut self) -> Notice {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let mut notices = self.state.take_notices().into_iter();
            if let Some(notice) = notices.find(|notice| !is_about_genres(notice)) {
                return notice;
            }
            let event = self
                .events
                .recv_deadline(deadline)
                .expect("no message came");
            self.state.apply(event);
        }
    }

    /// Add Love Song, and give back what its message can undo.
    fn add(&mut self, target: SongTarget) -> AddedSong {
        let song = self.love_song();
        self.state.add_song(song, target);
        match self.next_notice() {
            Notice::Added { added, .. } => added,
            other => panic!("not added: {other:?}"),
        }
    }

    fn love_song(&self) -> TrackId {
        self.state
            .tracks()
            .all()
            .iter()
            .find(|song| song.track.display_title() == "Love Song")
            .unwrap()
            .track
            .id()
    }

    fn set_named(&self, name: &str) -> SetId {
        self.state
            .set_entries()
            .iter()
            .find(|entry| entry.name == name)
            .unwrap()
            .id
    }

    fn answer(&self) -> Option<Answer> {
        answer_for(self.state.tracks().find(self.love_song())?, TAG)
    }

    fn stored_songs(&self, set: SetId) -> Vec<TrackId> {
        open(&self.path).sets().open(set).unwrap().songs().collect()
    }

    fn has_sound(&self) -> bool {
        let library = open(&self.path);
        let members = library.sound_tags().members(SOUND).unwrap();
        members.contains(&self.love_song())
    }
}

fn is_about_genres(notice: &Notice) -> bool {
    matches!(notice, Notice::Error(message) if message.starts_with("The genre of"))
}

fn save_sound_unlike_every_song(library: &Library) {
    let sound_tags = library.sound_tags();
    sound_tags
        .cache_term_embeddings(&|_| {
            let mut unlike = vec![0.0; 512];
            unlike[511] = 1.0;
            Ok(unlike)
        })
        .unwrap();
    sound_tags.save(SOUND).unwrap();
}

fn tag() -> SongTarget {
    SongTarget::PersonalTag(TAG.into())
}

fn sound() -> SongTarget {
    SongTarget::SoundTag(SOUND.into())
}

fn told(message: &str) -> Notice {
    Notice::Info(message.into())
}

// ── A set that is not open ──────────────────────────────────────────────

#[test]
fn a_song_added_to_a_set_that_is_not_open_joins_it_without_opening_it() {
    let mut app = App::new("stored-set");
    let (song, my_set) = (app.love_song(), app.set_named("My set"));

    app.state.add_song(song, SongTarget::Set(my_set));
    let notice = app.next_notice();

    let Notice::Added { message, .. } = notice else {
        panic!("not added: {notice:?}");
    };
    assert_eq!(message, "Added Love Song to My set");
    assert_eq!(app.stored_songs(my_set), [song]);
    assert_eq!(app.state.navigation().current(), &Area::Library);
    assert_eq!(app.state.set_panel().set().unwrap().name, "Friday");
}

#[test]
fn a_set_that_was_added_to_lists_the_song_in_its_entry() {
    let mut app = App::new("stored-entry");
    let (song, my_set) = (app.love_song(), app.set_named("My set"));

    app.add(SongTarget::Set(my_set));

    app.until(|state| state.set_entries()[0].songs == [song]);
}

#[test]
fn undoing_takes_the_song_out_of_a_set_that_is_not_open() {
    let mut app = App::new("stored-undo");
    let my_set = app.set_named("My set");
    let added = app.add(SongTarget::Set(my_set));
    app.until(|state| !state.set_entries()[0].songs.is_empty());

    app.state.undo_add(added);

    app.until(|state| state.set_entries()[0].songs.is_empty());
    assert_eq!(app.stored_songs(my_set), []);
}

#[test]
fn a_song_a_closed_set_has_is_said_to_be_there() {
    let mut app = App::new("stored-already");
    let (song, my_set) = (app.love_song(), app.set_named("My set"));
    app.add(SongTarget::Set(my_set));

    app.state.add_song(song, SongTarget::Set(my_set));

    assert_eq!(app.next_notice(), told("Love Song is already in My set"));
    assert_eq!(app.stored_songs(my_set), [song]);
}

// ── The open set ────────────────────────────────────────────────────────

#[test]
fn adding_to_the_open_set_is_one_of_its_own_edits() {
    let mut app = App::new("open-edit");
    let friday = app.set_named("Friday");
    app.add(SongTarget::Set(friday));

    app.state.undo_set_edit();

    assert_eq!(app.state.set_panel().set().unwrap().songs().count(), 0);
}

#[test]
fn adding_to_the_open_set_leaves_its_selection() {
    let mut app = App::new("open-selection");
    let friday = app.set_named("Friday");

    app.add(SongTarget::Set(friday));

    assert_eq!(app.state.set_panel().selected(), None);
}

#[test]
fn a_song_the_open_set_has_is_said_to_be_there() {
    let mut app = App::new("open-already");
    let (song, friday) = (app.love_song(), app.set_named("Friday"));
    app.add(SongTarget::Set(friday));

    app.state.add_song(song, SongTarget::Set(friday));

    assert_eq!(app.next_notice(), told("Love Song is already in Friday"));
}

#[test]
fn undoing_takes_the_song_out_of_the_open_set() {
    let mut app = App::new("open-undo");
    let friday = app.set_named("Friday");
    let added = app.add(SongTarget::Set(friday));

    app.state.undo_add(added);

    assert_eq!(app.state.set_panel().set().unwrap().songs().count(), 0);
}

#[test]
fn a_song_taken_out_after_the_set_was_opened_has_changed_since() {
    let mut app = App::new("moved-since");
    let (song, my_set) = (app.love_song(), app.set_named("My set"));
    let added = app.add(SongTarget::Set(my_set));
    app.state.open_area(Area::Set(my_set));
    app.until(|state| state.set_panel().set().unwrap().id == my_set);
    app.state.remove_from_set(song);

    app.state.undo_add(added);

    assert_eq!(
        app.next_notice(),
        told("Love Song has changed in My set since, so nothing was undone")
    );
    assert_eq!(app.state.set_panel().set().unwrap().songs().count(), 0);
}

// ── Personal tags ───────────────────────────────────────────────────────

#[test]
fn a_song_added_to_a_personal_tag_is_answered_yes() {
    let mut app = App::new("tag");

    app.add(tag());

    app.until(|state| state.tracks().count_with(TAG) == 2);
    assert_eq!(app.answer(), Some(Answer::Yes));
}

#[test]
fn undoing_brings_an_answer_of_partly_back() {
    let mut app = App::new("tag-undo");
    let song = app.love_song();
    app.state.select_song(song);
    app.state.answer_for_selected(TAG.into(), Answer::Partly);
    app.until(|state| state.tracks().count_with(TAG) == 2);
    let added = app.add(tag());
    app.until(|state| answer_for(state.tracks().find(song).unwrap(), TAG) == Some(Answer::Yes));

    app.state.undo_add(added);

    app.until(|state| answer_for(state.tracks().find(song).unwrap(), TAG) == Some(Answer::Partly));
}

#[test]
fn a_song_that_fully_has_the_tag_is_said_to_be_there() {
    let mut app = App::new("tag-already");
    let song = app.love_song();
    app.add(tag());

    app.state.add_song(song, tag());

    assert_eq!(app.next_notice(), told("Love Song is already in LYRICAL"));
}

#[test]
fn a_tag_answered_no_since_keeps_that_answer() {
    let mut app = App::new("tag-since");
    let song = app.love_song();
    let added = app.add(tag());
    app.state.select_song(song);
    app.state.answer_for_selected(TAG.into(), Answer::No);

    app.state.undo_add(added);

    assert_eq!(
        app.next_notice(),
        told("Love Song has changed in LYRICAL since, so nothing was undone")
    );
    app.until(|state| answer_for(state.tracks().find(song).unwrap(), TAG) == Some(Answer::No));
}

// ── Sound tags ──────────────────────────────────────────────────────────

#[test]
fn a_song_added_to_a_sound_tag_has_it_until_undone() {
    let mut app = App::new("sound");
    let added = app.add(sound());
    app.until(|state| state.saved_sound_tag_counts() == [(SOUND.to_string(), 1)]);
    let had_it = app.has_sound();

    app.state.undo_add(added);
    app.until(|state| state.saved_sound_tag_counts() == [(SOUND.to_string(), 0)]);

    assert!(had_it);
    assert!(!app.has_sound());
}

#[test]
fn a_song_that_has_the_sound_is_said_to_be_there() {
    let mut app = App::new("sound-already");
    let song = app.love_song();
    app.add(sound());

    app.state.add_song(song, sound());

    assert_eq!(app.next_notice(), told("Love Song is already in piano"));
}

#[test]
fn a_sound_switched_off_since_stays_off() {
    let mut app = App::new("sound-since");
    let song = app.love_song();
    let added = app.add(sound());
    app.state.select_song(song);
    app.state.switch_sound_for_selected(SOUND.into(), false);

    app.state.undo_add(added);

    assert_eq!(
        app.next_notice(),
        told("Love Song has changed in piano since, so nothing was undone")
    );
}

// ── Pasting ─────────────────────────────────────────────────────────────

/// A library with the songs a, b, c and Love Song, showing Friday, which has
/// a, b and c.
fn app_showing_friday(name: &str) -> (App, SetId, [TrackId; 3]) {
    let path = library_of(name, &["a", "b", "c", "Love Song"]);
    let library = open(&path);
    let songs = ["a", "b", "c"].map(|song| {
        let path = support::path_of(song);
        library.catalog().track_id_at(&path).unwrap().unwrap()
    });
    let mut friday = library.create_set("Friday", None).unwrap();
    for song in songs {
        friday.add_at_end(song);
    }
    library.save_set(&friday).unwrap();
    let (state, events) = state_on(&path);
    let mut app = App {
        state,
        events,
        path,
    };
    app.state.load_library();
    app.until(|state| state.set_panel().set().is_some() && !state.tracks().is_empty());
    app.state.open_area(Area::Set(friday.id));
    (app, friday.id, songs)
}

fn open_songs(app: &App) -> Vec<TrackId> {
    app.state.set_panel().set().unwrap().songs().collect()
}

#[test]
fn a_song_pasted_in_a_set_goes_after_the_selected_one_and_is_selected() {
    let (mut app, _, [a, b, c]) = app_showing_friday("paste-after");
    let song = app.love_song();
    app.state.select_set_song(b);

    app.state.paste_song(song);

    assert_eq!(open_songs(&app), [a, b, song, c]);
    assert_eq!(app.state.set_panel().selected(), Some(song));
}

#[test]
fn a_song_pasted_in_a_set_with_none_selected_goes_last() {
    let (mut app, _, [a, b, c]) = app_showing_friday("paste-last");
    let song = app.love_song();

    app.state.paste_song(song);

    assert_eq!(open_songs(&app), [a, b, c, song]);
}

#[test]
fn undoing_a_paste_takes_the_song_out_of_its_place() {
    let (mut app, _, [a, b, c]) = app_showing_friday("paste-undo");
    let song = app.love_song();
    app.state.select_set_song(a);
    app.state.paste_song(song);
    let Notice::Added { added, .. } = app.next_notice() else {
        panic!("not added");
    };

    app.state.undo_add(added);

    assert_eq!(open_songs(&app), [a, b, c]);
}

#[test]
fn pasting_a_song_the_set_has_moves_nothing_and_says_so() {
    let (mut app, _, [a, b, c]) = app_showing_friday("paste-twice");
    app.state.select_set_song(c);

    app.state.paste_song(a);

    assert_eq!(app.next_notice(), told("a is already in Friday"));
    assert_eq!(open_songs(&app), [a, b, c]);
    assert_eq!(app.state.set_panel().selected(), Some(c));
}

#[test]
fn a_song_pasted_on_a_personal_tag_is_answered_yes() {
    let mut app = App::new("paste-tag");
    app.state.open_area(Area::PersonalTag(TAG.into()));

    app.state.paste_song(app.love_song());

    let song = app.love_song();
    app.until(|state| answer_for(state.tracks().find(song).unwrap(), TAG) == Some(Answer::Yes));
}

#[test]
fn a_song_pasted_on_a_sound_tag_has_it() {
    let mut app = App::new("paste-sound");
    app.state.open_area(Area::SoundTag(SOUND.into()));

    app.state.paste_song(app.love_song());

    app.next_notice();
    assert!(app.has_sound());
}

#[test]
fn a_song_pasted_in_library_goes_nowhere() {
    let mut app = App::new("paste-library");
    let song = app.love_song();
    let [my_set, friday] = ["My set", "Friday"].map(|name| app.set_named(name));

    app.state.paste_song(song);

    assert!(app.state.take_notices().is_empty());
    assert!(app.stored_songs(my_set).is_empty());
    assert!(app.stored_songs(friday).is_empty());
}

#[test]
fn a_song_is_copied_for_other_apps_as_artist_and_title() {
    let path = library_of("copy-words", &[]);
    let song = open(&path)
        .catalog()
        .upsert_track(&TrackMetadata {
            path: support::path_of("Love Song"),
            title: Some("Love Song".into()),
            artist: Some("Ke Ahi".into()),
            ..TrackMetadata::default()
        })
        .unwrap();
    let (state, events) = state_on(&path);
    let mut app = App {
        state,
        events,
        path,
    };
    app.state.load_library();
    app.until(|state| !state.tracks().is_empty());

    assert_eq!(app.state.artist_and_title(song), "Ke Ahi – Love Song");
}

// ── A set and what is beside it ─────────────────────────────────────────

#[test]
fn a_song_chosen_beside_a_set_is_in_hand_until_one_in_the_set_is_chosen() {
    let (mut app, _, [a, b, _]) = app_showing_friday("in-hand");
    let song = app.love_song();
    app.state.select_set_song(a);

    app.state.select_song(song);
    let after_beside = app.state.song_in_hand();
    app.state.select_set_song(b);

    assert_eq!(after_beside, Some(song));
    assert_eq!(app.state.song_in_hand(), Some(b));
}

#[test]
fn the_open_sets_length_follows_its_songs() {
    let (mut app, friday, _) = app_showing_friday("length");
    let song = app.love_song();
    let length = |state: &LibraryState| {
        let entry = state.set_entries().iter().find(|entry| entry.id == friday);
        entry.unwrap().length_secs
    };
    let before = length(&app.state);

    app.state.add_or_remove_song(song);

    app.until(|state| length(state) > before);
}
