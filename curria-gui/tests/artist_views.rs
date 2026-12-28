//! Going from a song to its artist or album, and what the Library then says
//! about them, in the real main window. GPUI's macOS platform runs only on
//! the main thread, so these don't use the test harness.

mod support;

use curria::SongTarget;
use curria::catalog::{TrackId, TrackMetadata};
use curria::sets::SetId;
use curria_gui::state::{Area, ArtistSummary, LibraryState, SetUse};
use gpui_kit::ElementId;
use support::window::Ui;
use support::{TAG, library_of, open, path_of};

/// "Little Heart" and "Juno" by Harold Budd, the first on The Pearl, "Ke Ahi"
/// by Kora, and "Untitled", which says neither. The sets are "Friday" and
/// "Sunday Wave", which is the latest and so the open one.
struct Budd {
    ui: Ui,
    friday: SetId,
    sunday: SetId,
}

impl Budd {
    fn new(name: &str) -> Self {
        let path = library_of(name, &["Little Heart", "Juno", "Ke Ahi", "Untitled"]);
        let library = open(&path);
        let says = |title: &str, artist: &str, album: Option<&str>| {
            let metadata = TrackMetadata {
                path: path_of(title),
                artist: Some(artist.into()),
                album: album.map(str::to_string),
                ..TrackMetadata::default()
            };
            library.catalog().upsert_track(&metadata).unwrap();
        };
        says("Little Heart", "Harold Budd", Some("The Pearl"));
        says("Juno", "Harold Budd", None);
        says("Ke Ahi", "Kora", None);
        let friday = library.create_set("Friday", None).unwrap().id;
        let sunday = library.create_set("Sunday Wave", None).unwrap().id;
        let mut ui = Ui::on(path);
        ui.until(|state| state.set_panel().set().is_some());
        Self { ui, friday, sunday }
    }

    /// The same, with the Library narrowed to Harold Budd.
    fn narrowed(name: &str) -> Self {
        let mut budd = Self::new(name);
        budd.go_to_artist_of("Little Heart");
        budd
    }

    fn go_to_artist_of(&mut self, title: &str) {
        let song = self.ui.song(title);
        self.ui
            .act(|state| state.go_to(state.artist_of(song).unwrap(), song));
    }

    fn shown(&mut self) -> Vec<TrackId> {
        self.ui
            .read(|state| state.shown_order().iter().copied().collect())
    }

    fn songs(&mut self, titles: &[&str]) -> Vec<TrackId> {
        titles.iter().map(|title| self.ui.song(title)).collect()
    }

    fn sets_said(&mut self) -> Vec<String> {
        self.ui.read(sets_said)
    }
}

fn summary(state: &LibraryState) -> ArtistSummary {
    state.artist_summary().expect("the Library is narrowed")
}

fn sets_said(state: &LibraryState) -> Vec<String> {
    summary(state).sets.iter().map(SetUse::words).collect()
}

fn row(list: &'static str, song: TrackId) -> ElementId {
    (list, song.0 as u64).into()
}

fn set_link(set: SetId) -> ElementId {
    ("narrowed-set", set.0 as u64).into()
}

// ── The menu ────────────────────────────────────────────────────────────

fn go_to_artist_from_the_library() {
    let mut budd = Budd::new("artist-library");
    let juno = budd.ui.song("Juno");

    budd.ui.right_click(row("song", juno));
    budd.ui.press("down");
    budd.ui.press("down");
    budd.ui.press("enter");

    let expected = budd.songs(&["Little Heart", "Juno"]);
    assert_eq!(budd.shown(), expected);
    assert_eq!(budd.ui.read(LibraryState::selected_id), Some(juno));
}

fn go_to_album_from_a_tag() {
    let mut budd = Budd::new("artist-tag");
    let little_heart = budd.ui.song("Little Heart");
    budd.ui
        .act(|state| state.add_song(little_heart, SongTarget::PersonalTag(TAG.into())));
    budd.ui.until(|state| state.tracks().count_with(TAG) == 2);
    budd.ui
        .act(|state| state.open_area(Area::PersonalTag(TAG.into())));

    budd.ui.right_click(row("song", little_heart));
    for _ in 0..3 {
        budd.ui.press("down");
    }
    budd.ui.press("enter");

    assert_eq!(budd.ui.area(), Area::Library);
    assert_eq!(budd.shown(), [little_heart]);
}

fn go_to_artist_from_a_set() {
    let mut budd = Budd::new("artist-set");
    let little_heart = budd.ui.song("Little Heart");
    let sunday = budd.sunday;
    budd.ui.act(|state| state.open_area(Area::Set(sunday)));
    budd.ui.act(|state| state.add_or_remove_song(little_heart));

    budd.ui.right_click(row("set-song", little_heart));
    budd.ui.press("down");
    budd.ui.press("down");
    budd.ui.press("enter");

    let expected = budd.songs(&["Little Heart", "Juno"]);
    assert_eq!(budd.ui.area(), Area::Library);
    assert_eq!(budd.shown(), expected);
    assert_eq!(budd.ui.read(LibraryState::selected_id), Some(little_heart));
}

/// The arrows pass over disabled items, so the third is Add personal tag.
fn go_to_album_is_disabled_for_a_song_with_no_album() {
    let mut budd = Budd::new("artist-no-album");
    let juno = budd.ui.song("Juno");

    budd.ui.right_click(row("song", juno));
    for _ in 0..3 {
        budd.ui.press("down");
    }
    budd.ui.press("enter");

    assert!(budd.ui.read(|state| state.album_of(juno).is_none()));
    assert!(budd.ui.read(|state| state.tracks().narrowing().is_none()));
}

fn both_are_disabled_for_a_song_that_says_neither() {
    let mut budd = Budd::new("artist-neither");
    let untitled = budd.ui.song("Untitled");

    budd.ui.right_click(row("song", untitled));
    budd.ui.press("down");
    budd.ui.press("down");
    budd.ui.press("enter");

    assert!(budd.ui.read(|state| state.tracks().narrowing().is_none()));
}

// ── The chip and the search box ─────────────────────────────────────────

fn the_chip_brings_the_whole_library_back() {
    let mut budd = Budd::narrowed("artist-chip");
    let little_heart = budd.ui.song("Little Heart");

    budd.ui.click("stop-narrowing");

    let all = budd.ui.read(|state| state.tracks().len());
    assert_eq!(budd.shown().len(), all);
    assert_eq!(budd.ui.read(LibraryState::selected_id), Some(little_heart));
    assert!(budd.ui.bounds("stop-narrowing").is_none());
}

fn going_to_an_artist_empties_the_search_box() {
    let mut budd = Budd::new("artist-box");
    budd.ui.press("cmd-f");
    budd.ui.type_words("heart");

    budd.go_to_artist_of("Little Heart");
    budd.ui.press("cmd-f");
    budd.ui.type_words("juno");

    let query = budd.ui.read(|state| state.search().query().to_string());
    assert_eq!(query, "juno");
}

// ── What it says ────────────────────────────────────────────────────────

fn a_song_added_to_the_open_set_is_counted_there_at_once() {
    let mut budd = Budd::narrowed("artist-open-set");
    let (juno, sunday) = (budd.ui.song("Juno"), budd.sunday);

    budd.ui
        .act(|state| state.add_song(juno, SongTarget::Set(sunday)));

    assert_eq!(budd.sets_said(), ["Sunday Wave (1)"]);
}

fn a_song_taken_out_of_the_open_set_is_no_longer_counted() {
    let mut budd = Budd::narrowed("artist-taken-out");
    let (juno, sunday) = (budd.ui.song("Juno"), budd.sunday);
    budd.ui
        .act(|state| state.add_song(juno, SongTarget::Set(sunday)));

    budd.ui.act(|state| state.remove_from_set(juno));

    assert!(budd.sets_said().is_empty());
}

fn a_song_added_to_a_set_that_is_not_open_is_counted_there() {
    let mut budd = Budd::narrowed("artist-other-set");
    let (juno, friday) = (budd.ui.song("Juno"), budd.friday);

    budd.ui
        .act(|state| state.add_song(juno, SongTarget::Set(friday)));

    budd.ui.until(|state| sets_said(state) == ["Friday (1)"]);
}

fn a_tag_given_to_a_song_is_said() {
    let mut budd = Budd::narrowed("artist-new-tag");
    let juno = budd.ui.song("Juno");

    budd.ui
        .act(|state| state.add_song(juno, SongTarget::PersonalTag(TAG.into())));

    budd.ui.until(|state| summary(state).tags == [TAG]);
}

fn a_set_on_the_line_opens() {
    let mut budd = Budd::narrowed("artist-set-link");
    let (juno, sunday) = (budd.ui.song("Juno"), budd.sunday);
    budd.ui
        .act(|state| state.add_song(juno, SongTarget::Set(sunday)));

    budd.ui.click(set_link(sunday));

    assert_eq!(budd.ui.area(), Area::Set(sunday));
}

fn a_tag_on_the_line_opens() {
    let mut budd = Budd::narrowed("artist-tag-link");
    let juno = budd.ui.song("Juno");
    budd.ui
        .act(|state| state.add_song(juno, SongTarget::PersonalTag(TAG.into())));
    budd.ui.until(|state| summary(state).tags == [TAG]);

    budd.ui
        .click(gpui_kit::SharedString::from(format!("narrowed-tag-{TAG}")));

    assert_eq!(budd.ui.area(), Area::PersonalTag(TAG.into()));
}

macro_rules! run {
    ($($case:ident),* $(,)?) => {
        $(
            $case();
            println!("{} ... ok", stringify!($case));
        )*
    };
}

#[cfg(target_os = "macos")]
fn main() {
    run![
        go_to_artist_from_the_library,
        go_to_album_from_a_tag,
        go_to_artist_from_a_set,
        go_to_album_is_disabled_for_a_song_with_no_album,
        both_are_disabled_for_a_song_that_says_neither,
        the_chip_brings_the_whole_library_back,
        going_to_an_artist_empties_the_search_box,
        a_song_added_to_the_open_set_is_counted_there_at_once,
        a_song_taken_out_of_the_open_set_is_no_longer_counted,
        a_song_added_to_a_set_that_is_not_open_is_counted_there,
        a_tag_given_to_a_song_is_said,
        a_set_on_the_line_opens,
        a_tag_on_the_line_opens,
    ];
}

#[cfg(not(target_os = "macos"))]
fn main() {}
