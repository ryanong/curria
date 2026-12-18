use super::*;

const A: TrackId = TrackId(1);
const B: TrackId = TrackId(2);
const C: TrackId = TrackId(3);
const D: TrackId = TrackId(4);

fn section(name: &str, songs: &[TrackId]) -> Section {
    Section {
        name: name.into(),
        songs: songs.to_vec(),
    }
}

/// Beginning [A, B], Middle [C], End [D].
fn journey() -> Journey {
    Journey::with_sections(
        JourneyId(1),
        "Friday",
        vec![
            section("Beginning", &[A, B]),
            section("Middle", &[C]),
            section("End", &[D]),
        ],
    )
}

fn songs_of(journey: &Journey, section: usize) -> Vec<TrackId> {
    journey.sections()[section].songs.clone()
}

#[test]
fn a_new_journey_starts_with_beginning_middle_and_end() {
    let journey = Journey::new(JourneyId(1), "Friday");

    let names: Vec<_> = journey.sections().iter().map(|s| s.name.as_str()).collect();

    assert_eq!(names, ["Beginning", "Middle", "End"]);
}

#[test]
fn a_song_added_between_two_songs_takes_the_place_between_them() {
    let mut journey = journey();

    journey.place(TrackId(9), Place::new(0, 1)).unwrap();

    assert_eq!(songs_of(&journey, 0), [A, TrackId(9), B]);
}

#[test]
fn a_song_moved_later_in_its_section_lands_before_the_song_it_was_dropped_on() {
    let mut journey = journey();
    journey.place(C, Place::new(0, 2)).unwrap();

    journey.place(A, Place::new(0, 2)).unwrap();

    assert_eq!(songs_of(&journey, 0), [B, A, C]);
}

#[test]
fn a_song_moved_earlier_in_its_section_lands_at_the_place() {
    let mut journey = journey();

    journey.place(B, Place::new(0, 0)).unwrap();

    assert_eq!(songs_of(&journey, 0), [B, A]);
}

#[test]
fn a_song_moved_to_another_section_leaves_its_own() {
    let mut journey = journey();

    journey.place(A, Place::new(2, 0)).unwrap();

    assert_eq!(songs_of(&journey, 0), [B]);
    assert_eq!(songs_of(&journey, 2), [A, D]);
}

#[test]
fn a_song_added_twice_moves_and_is_not_repeated() {
    let mut journey = journey();

    journey.place(D, Place::new(0, 0)).unwrap();

    assert_eq!(journey.songs().collect::<Vec<_>>(), [D, A, B, C]);
}

#[test]
fn a_place_past_the_end_of_a_section_is_refused_and_changes_nothing() {
    let mut journey = journey();

    let placed = journey.place(TrackId(9), Place::new(1, 5));

    assert!(placed.is_err());
    assert_eq!(journey, self::journey());
}

#[test]
fn removing_a_section_keeps_its_songs_in_order_in_the_one_before() {
    let mut journey = journey();
    journey.place(TrackId(9), Place::new(1, 1)).unwrap();

    journey.remove_section(1).unwrap();

    assert_eq!(journey.sections().len(), 2);
    assert_eq!(songs_of(&journey, 0), [A, B, C, TrackId(9)]);
}

#[test]
fn removing_the_first_section_moves_its_songs_to_the_start_of_the_next() {
    let mut journey = journey();

    journey.remove_section(0).unwrap();

    assert_eq!(songs_of(&journey, 0), [A, B, C]);
}

#[test]
fn the_last_section_cannot_be_removed() {
    let mut journey = Journey::with_sections(JourneyId(1), "Solo", vec![section("All", &[A])]);

    assert!(journey.remove_section(0).is_err());
}

#[test]
fn a_section_moves_with_its_songs() {
    let mut journey = journey();

    journey.move_section(2, 0).unwrap();

    assert_eq!(journey.songs().collect::<Vec<_>>(), [D, A, B, C]);
}

#[test]
fn sorting_keeps_every_song_in_its_section() {
    let mut journey = journey();
    journey.place(TrackId(9), Place::new(0, 0)).unwrap();

    journey.sort_within_sections(|a, b| b.cmp(&a));

    assert_eq!(songs_of(&journey, 0), [TrackId(9), B, A]);
    assert_eq!(songs_of(&journey, 1), [C]);
}

#[test]
fn a_section_needs_a_name() {
    let mut journey = journey();

    assert!(journey.rename_section(0, "  ").is_err());
}

#[test]
fn nudging_a_song_later_swaps_it_with_the_next() {
    let mut journey = journey();

    journey.nudge(A, true).unwrap();

    assert_eq!(songs_of(&journey, 0), [B, A]);
}

#[test]
fn nudging_the_last_song_of_a_section_later_starts_the_next_section() {
    let mut journey = journey();

    journey.nudge(B, true).unwrap();

    assert_eq!(songs_of(&journey, 0), [A]);
    assert_eq!(songs_of(&journey, 1), [B, C]);
}

#[test]
fn nudging_the_first_song_of_a_section_earlier_ends_the_section_before() {
    let mut journey = journey();

    journey.nudge(C, false).unwrap();

    assert_eq!(songs_of(&journey, 0), [A, B, C]);
}

#[test]
fn nudging_the_first_song_of_the_journey_earlier_leaves_it_first() {
    let mut journey = journey();

    journey.nudge(A, false).unwrap();

    assert_eq!(journey, self::journey());
}

#[test]
fn nudging_a_section_later_moves_it_past_the_next() {
    let mut journey = journey();

    journey.nudge_section_of(A, true).unwrap();

    assert_eq!(journey.songs().collect::<Vec<_>>(), [C, A, B, D]);
}

#[test]
fn a_renamed_section_keeps_its_songs() {
    let mut journey = journey();

    journey.rename_section(1, "Peak").unwrap();

    assert_eq!(journey.sections()[1].name, "Peak");
    assert_eq!(songs_of(&journey, 1), [C]);
}
