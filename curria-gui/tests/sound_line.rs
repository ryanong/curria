//! The line among a sound's songs, moved in the real window: in the list,
//! along the graph and by key. Every description sounds like "example". GPUI's
//! macOS platform runs only on the main thread, so these don't use the test
//! harness.

mod support;

use std::time::Duration;

use curria_gui::state::{Area, TagTab};
use gpui_kit::{Pixels, point, px};
use support::library_of;
use support::window::Ui;

const SONGS: usize = 40;
const ROW: f32 = 44.0;

/// "singing bowls" beside 40 songs in the smallest window, with `above` of
/// them above the line.
fn trying_bowls(name: &str, above: usize) -> Ui {
    let titles: Vec<String> = (1..SONGS).map(|nth| format!("song {nth}")).collect();
    let titles: Vec<&str> = titles.iter().map(String::as_str).collect();
    let mut ui = Ui::small_with_sounds(library_of(name, &titles));
    ui.act(|state| state.open_area(Area::Sounds));
    ui.act(|state| state.find_sound("singing bowls"));
    ui.until(|state| state.sound_line().is_some());
    ui.act(|state| state.move_sound_line_below(above));
    ui
}

fn above(ui: &mut Ui) -> usize {
    ui.read(|state| state.sound_line().unwrap().above())
}

/// How many whole rows of the open tag's table are above the player.
fn songs_in_sight(ui: &mut Ui) -> usize {
    const PLAYER_TOP: Pixels = px(508.);
    (0..SONGS)
        .filter_map(|row| ui.bounds(("row", row)))
        .filter(|row| row.bottom() <= PLAYER_TOP)
        .count()
}

fn line_top(ui: &mut Ui) -> Pixels {
    ui.bounds("sound-line").expect("no line in sight").top()
}

fn line_is_in_the_list(ui: &mut Ui) -> bool {
    let list = ui.bounds("sound-list").unwrap();
    let line = ui.bounds("sound-line");
    line.is_some_and(|line| line.top() >= list.top() && line.bottom() <= list.bottom())
}

fn a_typed_description_lists_songs_on_return() {
    let mut ui = Ui::small_with_sounds(library_of("line-typed", &["a", "b"]));
    ui.act(|state| state.open_area(Area::Sounds));

    ui.click_labelled("Describe a sound");
    ui.type_words("singing bowls");
    ui.press("enter");
    ui.until(|state| state.sound_line().is_some());

    assert_eq!(
        ui.read(|state| state.sound_line().unwrap().phrase().to_string()),
        "singing bowls"
    );
}

fn the_line_is_dragged_three_songs_up() {
    let mut ui = trying_bowls("line-drag", 20);
    let line = ui.bounds("sound-line").unwrap().center();

    ui.carry("sound-line", "sound-line");
    ui.carry_to(line - point(px(0.), px(3. * ROW)));
    ui.let_go();

    assert_eq!(above(&mut ui), 17);
    assert_eq!(
        ui.read(|state| state.keep_sound_line_words()),
        "Tag 17 songs"
    );
}

fn the_list_scrolls_on_while_the_line_is_held_at_its_bottom() {
    let mut ui = trying_bowls("line-edge", 3);
    let list = ui.bounds("sound-list").unwrap();

    ui.carry("sound-line", "sound-line");
    ui.carry_to(point(list.center().x, list.bottom() - px(4.)));
    ui.wait(Duration::from_secs(4));

    assert_eq!(above(&mut ui), SONGS);
}

fn dragging_along_the_graph_moves_the_line_and_the_list_follows() {
    let mut ui = trying_bowls("line-graph", 35);

    ui.hold_along("likeness-graph", 0.9, 0.16);
    ui.let_go();

    assert_eq!(above(&mut ui), 7);
    assert!(line_is_in_the_list(&mut ui));
}

fn the_arrow_keys_move_the_line_a_song_at_a_time() {
    let mut ui = trying_bowls("line-keys", 20);

    ui.press("down");
    assert_eq!(above(&mut ui), 21);

    ui.press("up");
    ui.press("up");
    assert_eq!(above(&mut ui), 19);
}

fn the_list_follows_a_line_moved_out_of_sight_by_key() {
    let mut ui = trying_bowls("line-follow", 5);

    for _ in 0..12 {
        ui.press("down");
    }

    assert!(line_is_in_the_list(&mut ui));
}

fn a_song_plays_from_where_its_shape_is_clicked_and_the_line_stays() {
    let mut ui = trying_bowls("line-shape", 5);
    let song = ui.song("song 3");

    ui.click(format!("shape-{}", song.0));
    ui.until_plays("song 3");

    let played = ui.read(|state| state.player().playhead(song)).unwrap();
    assert!((played - 0.5).abs() < 0.02, "{played}");
    assert_eq!(above(&mut ui), 5);
}

fn six_songs_show_beside_the_line_in_the_smallest_window() {
    let mut ui = trying_bowls("line-small", 20);

    let list = ui.bounds("sound-list").unwrap();

    assert!(list.size.height >= px(7. * ROW), "{:?}", list.size);
}

fn six_songs_of_a_saved_sound_tag_show_in_the_smallest_window() {
    let mut ui = trying_bowls("line-small-saved", 20);
    ui.act(|state| state.keep_sound_line());
    ui.until(|state| state.songs_with_open_tag() == 20);
    assert!(songs_in_sight(&mut ui) >= 6);

    ui.act(|state| state.open_tag_tab(TagTab::Suggestions));
    ui.until(|state| state.lists_suggestions());
    assert!(songs_in_sight(&mut ui) >= 6);
}

fn the_button_and_the_graph_stay_while_the_songs_scroll() {
    let mut ui = trying_bowls("line-scroll", 20);
    let (line, graph) = (line_top(&mut ui), ui.bounds("likeness-graph"));

    ui.scroll_down("sound-list", px(ROW));

    assert_eq!(line_top(&mut ui), line - px(ROW));
    assert_eq!(ui.bounds("likeness-graph"), graph);
    assert!(ui.bounds("keep-line").is_some());
}

#[cfg(target_os = "macos")]
fn main() {
    let cases: [(&str, fn()); 10] = [
        (
            "a_typed_description_lists_songs_on_return",
            a_typed_description_lists_songs_on_return,
        ),
        (
            "the_line_is_dragged_three_songs_up",
            the_line_is_dragged_three_songs_up,
        ),
        (
            "the_list_scrolls_on_while_the_line_is_held_at_its_bottom",
            the_list_scrolls_on_while_the_line_is_held_at_its_bottom,
        ),
        (
            "dragging_along_the_graph_moves_the_line_and_the_list_follows",
            dragging_along_the_graph_moves_the_line_and_the_list_follows,
        ),
        (
            "the_arrow_keys_move_the_line_a_song_at_a_time",
            the_arrow_keys_move_the_line_a_song_at_a_time,
        ),
        (
            "the_list_follows_a_line_moved_out_of_sight_by_key",
            the_list_follows_a_line_moved_out_of_sight_by_key,
        ),
        (
            "a_song_plays_from_where_its_shape_is_clicked_and_the_line_stays",
            a_song_plays_from_where_its_shape_is_clicked_and_the_line_stays,
        ),
        (
            "six_songs_show_beside_the_line_in_the_smallest_window",
            six_songs_show_beside_the_line_in_the_smallest_window,
        ),
        (
            "six_songs_of_a_saved_sound_tag_show_in_the_smallest_window",
            six_songs_of_a_saved_sound_tag_show_in_the_smallest_window,
        ),
        (
            "the_button_and_the_graph_stay_while_the_songs_scroll",
            the_button_and_the_graph_stay_while_the_songs_scroll,
        ),
    ];
    for (name, case) in cases {
        case();
        println!("{name} ... ok");
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {}
