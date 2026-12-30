//! The row of filters, in the Library and beside a set, in the real main
//! window. GPUI's macOS platform runs only on the main thread, so these don't
//! use the test harness.

mod support;

use curria::features::MusicalKey;
use curria::infra::config::KeyNotation;
use curria::sets::IntensityLevel;
use curria_gui::state::{Area, BpmChoice, BpmRange, KeyFilter, LengthFilter, TagMatch};
use support::window::Ui;
use support::{SOUND, TAG, library_of, library_with_near_misses, open};

const SMALLEST: (f32, f32) = (960., 600.);
const DEFAULT: (f32, f32) = (1280., 860.);

/// The Library, with "Ke Ahi" at 96 BPM in 8A and "Odo" at 120.
fn library(name: &str) -> Ui {
    Ui::on(tempo_library(name))
}

fn tempo_library(name: &str) -> std::path::PathBuf {
    let path = library_of(name, &["Ke Ahi", "Odo", "Orion"]);
    for (song, bpm, key) in [("Ke Ahi", 96.0, "8A"), ("Odo", 120.0, "3B")] {
        let metadata = curria::catalog::TrackMetadata {
            path: support::path_of(song),
            title: Some(song.into()),
            duration_secs: Some(support::SONG_SECS),
            bpm: Some(bpm),
            key: Some(key.into()),
            ..Default::default()
        };
        open(&path).catalog().upsert_track(&metadata).unwrap();
    }
    path
}

/// The open set "Friday" has "Ke Ahi", selected.
fn beside_friday(name: &str, (width, height): (f32, f32)) -> Ui {
    let path = tempo_library(name);
    let friday = open(&path).create_set("Friday", None).unwrap().id;
    let mut ui = Ui::sized(path, width, height);
    ui.until(|state| state.set_panel().set().is_some());
    let ke_ahi = ui.song("Ke Ahi");
    ui.act(|state| state.open_area(Area::Set(friday)));
    ui.act(|state| state.add_or_remove_song(ke_ahi));
    ui.act(|state| state.select_set_song(ke_ahi));
    ui
}

fn titles(ui: &mut Ui) -> Vec<String> {
    let mut titles: Vec<_> = ui.read(|state| {
        let shown = state.shown_tracks();
        let titles = shown.iter().map(|song| song.track.display_title());
        titles.map(str::to_string).collect()
    });
    titles.sort();
    titles
}

fn bpm_choice(ui: &mut Ui) -> BpmChoice {
    ui.read(|state| state.filters().bpm.choice())
}

fn within(from: Option<u32>, to: Option<u32>) -> BpmChoice {
    BpmChoice::Within(BpmRange::new(from, to))
}

fn choose_notation(ui: &mut Ui, name: &str, notation: KeyNotation) {
    let file = std::env::temp_dir().join(format!("curria-{name}-{}.toml", std::process::id()));
    ui.act(|state| {
        state.keep_settings_in(file);
        state.choose_key_notation(notation);
    });
}

// ── The row ─────────────────────────────────────────────────────────────

const EVERY_FILTER: [&str; 6] = [
    "filter-Key",
    "filter-BPM",
    "filter-Intensity",
    "filter-Length",
    "filter-Tags",
    "filter-not-in-a-set",
];

/// Drawn whole: inside the window and on the row's one line.
fn assert_on_one_line(ui: &mut Ui, ids: &[&'static str], window_width: f32) {
    let top = ui.bounds(ids[0]).unwrap().top();
    for id in ids {
        let bounds = ui.bounds(*id).unwrap_or_else(|| panic!("{id} is missing"));
        assert_eq!(bounds.top(), top, "{id}");
        assert!(f32::from(bounds.right()) <= window_width, "{id}");
    }
}

fn the_library_shows_every_filter() {
    let mut ui = library("filters-library");

    assert_on_one_line(&mut ui, &EVERY_FILTER, DEFAULT.0);
    assert!(ui.bounds("filter-More").is_none());
}

fn beside_a_set_four_filters_and_more_show() {
    let mut ui = beside_friday("filters-set", DEFAULT);

    let shown = [
        "filter-Key",
        "filter-BPM",
        "filter-Intensity",
        "filter-Tags",
        "filter-More",
    ];
    assert_on_one_line(&mut ui, &shown, DEFAULT.0);
    ui.click("filter-More");
    assert!(ui.bounds("Under 4 min").is_some());
    assert!(ui.shows_labelled("Not in another set"));
}

fn in_the_smallest_window_more_has_the_tags_too() {
    let mut ui = beside_friday("filters-small", SMALLEST);

    let shown = [
        "filter-Key",
        "filter-BPM",
        "filter-Intensity",
        "filter-More",
    ];
    assert_on_one_line(&mut ui, &shown, SMALLEST.0);
    ui.click("filter-More");
    ui.click("no-personal-tag");

    assert!(ui.read(|state| state.filters().tags.wants_no_personal_tag()));
}

/// Long values wrap onto a second line instead of being cut off.
fn long_values_stay_inside_the_smallest_window() {
    let mut ui = beside_friday("filters-long", SMALLEST);
    ui.act(|state| {
        state.change_filters(|filters| {
            filters.key = KeyFilter::Is(MusicalKey::read("12A").unwrap());
            filters.bpm.choose(within(Some(120), Some(140)));
            filters.intensity = Some(IntensityLevel::HIGHEST);
        })
    });
    choose_notation(&mut ui, "filters-long", KeyNotation::Both);

    for id in [
        "filter-Key",
        "filter-BPM",
        "filter-Intensity",
        "filter-More",
    ] {
        let right = f32::from(ui.bounds(id).unwrap().right());
        assert!(right <= SMALLEST.0, "{id} is cut off");
    }
}

fn a_filter_that_is_on_shows_its_choice_until_cleared() {
    let mut ui = library("filters-clear");
    assert!(ui.bounds("clear-filters").is_none());
    ui.act(|state| state.change_filters(|filters| filters.bpm.choose(within(Some(95), Some(105)))));
    assert_eq!(ui.label("filter-BPM").as_deref(), Some("BPM: 95–105"));

    ui.click("clear-filters");

    assert_eq!(ui.label("filter-BPM").as_deref(), Some("BPM"));
    assert!(!ui.read(|state| state.has_filters_on()));
}

fn clear_shows_beside_a_set_too() {
    let mut ui = beside_friday("filters-clear-set", SMALLEST);
    ui.act(|state| state.change_filters(|filters| filters.not_in_a_set = true));

    ui.click("clear-filters");

    assert!(!ui.read(|state| state.has_filters_on()));
}

fn when_no_song_passes_a_button_clears_the_filters() {
    let mut ui = library("filters-nothing");
    ui.act(|state| state.change_filters(|filters| filters.length = Some(LengthFilter::Over7)));

    ui.click("show-every-song");

    assert_eq!(titles(&mut ui).len(), 4);
}

// ── Key ─────────────────────────────────────────────────────────────────

fn a_key_is_chosen_from_the_menu() {
    let mut ui = library("filters-key");

    ui.click("filter-Key");
    ui.click("key-8A");

    assert_eq!(titles(&mut ui), ["Ke Ahi"]);
    assert_eq!(ui.label("filter-Key").as_deref(), Some("Key: 8A"));
    assert!(ui.bounds("key-8A").is_none(), "the menu stayed open");
}

fn the_keys_are_written_as_chosen_in_settings() {
    let mut ui = library("filters-notation");
    ui.click("filter-Key");

    for (notation, words) in [
        (KeyNotation::Camelot, "8A"),
        (KeyNotation::Musical, "Am"),
        (KeyNotation::Both, "8A Am"),
    ] {
        choose_notation(&mut ui, "filters-notation", notation);
        assert_eq!(ui.label("key-8A").as_deref(), Some(words));
    }
}

fn a_chosen_key_follows_the_settings() {
    let mut ui = library("filters-follow");
    ui.click("filter-Key");
    ui.click("key-8A");

    choose_notation(&mut ui, "filters-follow", KeyNotation::Musical);

    assert_eq!(ui.label("filter-Key").as_deref(), Some("Key: Am"));
    assert_eq!(titles(&mut ui), ["Ke Ahi"]);
}

fn blending_keys_are_offered_only_beside_a_set() {
    let mut ui = library("filters-no-blend");
    ui.click("filter-Key");
    assert!(ui.bounds("key-blends").is_none());

    let mut ui = beside_friday("filters-blend", DEFAULT);
    ui.click("filter-Key");
    ui.click("key-blends");

    assert_eq!(ui.label("filter-Key").as_deref(), Some("Key: Blends"));
}

fn a_key_is_chosen_with_the_keyboard() {
    let mut ui = library("filters-keyboard");
    ui.click("filter-Key");

    ui.press("tab");
    ui.press("tab");
    ui.press("enter");

    assert_eq!(ui.label("filter-Key").as_deref(), Some("Key: 1A"));
}

// ── BPM ─────────────────────────────────────────────────────────────────

fn a_range_is_typed() {
    let mut ui = library("filters-range");
    ui.click("filter-BPM");

    ui.click("bpm-from");
    ui.type_words("95");
    ui.click("bpm-to");
    ui.type_words("105");

    assert_eq!(bpm_choice(&mut ui), within(Some(95), Some(105)));
    assert_eq!(titles(&mut ui), ["Ke Ahi"]);
}

/// Odo is listed for its double time.
fn one_end_may_be_left_empty() {
    let mut ui = library("filters-open-end");
    ui.click("filter-BPM");

    ui.click("bpm-from");
    ui.type_words("200");

    assert_eq!(titles(&mut ui), ["Odo"]);
}

fn ends_may_be_typed_the_wrong_way_round() {
    let mut ui = library("filters-turned");
    ui.click("filter-BPM");

    ui.click("bpm-from");
    ui.type_words("105");
    ui.click("bpm-to");
    ui.type_words("95");

    assert_eq!(bpm_choice(&mut ui), within(Some(95), Some(105)));
}

fn clearing_empties_the_typed_range() {
    let mut ui = library("filters-range-clear");
    ui.click("filter-BPM");
    ui.click("bpm-from");
    ui.type_words("95");
    ui.act(|state| state.clear_filters());

    ui.click("bpm-to");
    ui.type_words("100");

    assert_eq!(bpm_choice(&mut ui), within(None, Some(100)));
}

fn half_and_double_time_can_be_left_out() {
    let mut ui = library("filters-half");
    ui.act(|state| state.change_filters(|filters| filters.bpm.choose(within(Some(48), Some(48)))));
    assert_eq!(titles(&mut ui), ["Ke Ahi"]);

    ui.click("filter-BPM");
    ui.click("bpm-half-and-double");

    assert!(titles(&mut ui).is_empty());
}

fn songs_with_no_steady_tempo_can_be_asked_for() {
    let mut ui = library("filters-ambient");

    ui.click("filter-BPM");
    ui.click("bpm-none");

    assert_eq!(bpm_choice(&mut ui), BpmChoice::NoSteadyTempo);
}

fn close_to_the_selected_song_shows_its_range() {
    let mut ui = beside_friday("filters-close", DEFAULT);

    ui.click("filter-BPM");
    ui.click("bpm-close");

    assert_eq!(ui.label("filter-BPM").as_deref(), Some("BPM: 90–102"));
}

fn close_is_unavailable_without_a_bpm() {
    let mut ui = beside_friday("filters-not-close", DEFAULT);
    let orion = ui.song("Orion");
    ui.act(|state| state.add_or_remove_song(orion));
    ui.act(|state| state.select_set_song(orion));

    ui.click("filter-BPM");
    ui.click("bpm-close");

    assert_eq!(bpm_choice(&mut ui), BpmChoice::Any);
}

// ── Length, tags and sets ───────────────────────────────────────────────

fn a_length_is_chosen_from_the_menu() {
    let mut ui = library("filters-length");

    ui.click("filter-Length");
    ui.click_labelled("4 to 7 min");

    let length = ui.read(|state| state.filters().length);
    assert_eq!(length, Some(LengthFilter::From4To7));
}

fn several_tags_are_chosen_and_any_can_be_enough() {
    let path = library_with_near_misses("filters-tags", &["Ke Ahi"]);
    let song = open(&path)
        .catalog()
        .track_id_at(&support::path_of("Ke Ahi"))
        .unwrap()
        .unwrap();
    open(&path).sound_tags().switch(SOUND, song, true).unwrap();
    let mut ui = Ui::on(path);
    ui.until(|state| !state.saved_sound_tags().is_empty());

    ui.click("filter-Tags");
    ui.click(gpui_kit::SharedString::from(format!("personal-tag-{TAG}")));
    ui.click(gpui_kit::SharedString::from(format!("sound-tag-{SOUND}")));
    assert!(titles(&mut ui).is_empty(), "no song has both");

    ui.click(TagMatch::Any.name());

    assert_eq!(titles(&mut ui), ["Ke Ahi", "example"]);
}

fn not_in_a_set_is_turned_on_and_off() {
    let mut ui = library("filters-sets");

    ui.click("filter-not-in-a-set");
    assert!(ui.read(|state| state.has_filters_on()));

    ui.click("filter-not-in-a-set");
    assert!(!ui.read(|state| state.has_filters_on()));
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
        the_library_shows_every_filter,
        beside_a_set_four_filters_and_more_show,
        in_the_smallest_window_more_has_the_tags_too,
        long_values_stay_inside_the_smallest_window,
        a_filter_that_is_on_shows_its_choice_until_cleared,
        clear_shows_beside_a_set_too,
        when_no_song_passes_a_button_clears_the_filters,
        a_key_is_chosen_from_the_menu,
        the_keys_are_written_as_chosen_in_settings,
        a_chosen_key_follows_the_settings,
        blending_keys_are_offered_only_beside_a_set,
        a_key_is_chosen_with_the_keyboard,
        a_range_is_typed,
        one_end_may_be_left_empty,
        ends_may_be_typed_the_wrong_way_round,
        clearing_empties_the_typed_range,
        half_and_double_time_can_be_left_out,
        songs_with_no_steady_tempo_can_be_asked_for,
        close_to_the_selected_song_shows_its_range,
        close_is_unavailable_without_a_bpm,
        a_length_is_chosen_from_the_menu,
        several_tags_are_chosen_and_any_can_be_enough,
        not_in_a_set_is_turned_on_and_off,
    ];
}

#[cfg(not(target_os = "macos"))]
fn main() {}
