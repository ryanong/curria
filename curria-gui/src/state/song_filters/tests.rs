use std::collections::HashSet;

use curria::catalog::TrackId;
use curria::features::MusicalKey;
use curria::song_tempo::{ShownBpm, TempoSources};

use super::*;
use crate::state::test_tracks::{listed, sounding, with_fit, with_suggestion};

fn song() -> ListedTrack {
    listed(1, &[])
}

fn in_key(words: &str) -> ListedTrack {
    let mut song = song();
    song.key = MusicalKey::read(words);
    song
}

fn at_bpm(bpm: f64) -> ListedTrack {
    let mut song = song();
    song.tempo = ShownBpm::of(TempoSources {
        file_bpm: Some(bpm),
        ..Default::default()
    });
    song
}

fn with_no_steady_tempo() -> ListedTrack {
    let mut song = song();
    song.tempo = ShownBpm::Ambient;
    song
}

fn lasting(seconds: f64) -> ListedTrack {
    let mut song = song();
    song.track.source.duration_secs = Some(seconds);
    song
}

fn at_intensity(intensity: f32) -> ListedTrack {
    let mut song = song();
    song.intensity = Some(curria::IntensityCurve::new(
        [intensity; curria::features::INTENSITY_PARTS],
    ));
    song
}

fn filters(choose: impl FnOnce(&mut SongFilters)) -> SongFilters {
    let mut filters = SongFilters::default();
    choose(&mut filters);
    filters
}

fn keeps(filters: &SongFilters, song: &ListedTrack) -> bool {
    filters.keeps(song, &FittedTo::NOTHING, &HashSet::new())
}

fn within(from: Option<u32>, to: Option<u32>) -> SongFilters {
    filters(|filters| {
        filters
            .bpm
            .choose(BpmChoice::Within(BpmRange::new(from, to)))
    })
}

fn wanting_key(words: &str) -> SongFilters {
    filters(|filters| filters.key = KeyFilter::Is(MusicalKey::read(words).unwrap()))
}

fn wanting_length(length: LengthFilter) -> SongFilters {
    filters(|filters| filters.length = Some(length))
}

#[test]
fn with_nothing_chosen_every_song_passes_and_no_filter_is_on() {
    let filters = SongFilters::default();

    assert!(keeps(&filters, &song()));
    assert!(!filters.is_on(&FittedTo::NOTHING));
}

#[test]
fn a_song_must_pass_every_filter() {
    let mut both = within(Some(95), Some(105));
    both.key = KeyFilter::Is(MusicalKey::read("8A").unwrap());
    let mut fast = at_bpm(120.0);
    fast.key = MusicalKey::read("8A");

    assert!(!keeps(&both, &fast));
}

// ── Key ─────────────────────────────────────────────────────────────────

#[test]
fn a_key_keeps_only_songs_in_it() {
    let filters = wanting_key("8A");

    assert!(keeps(&filters, &in_key("8A")));
    assert!(!keeps(&filters, &in_key("9A")));
    assert!(!keeps(&filters, &song()));
}

#[test]
fn a_key_from_the_file_counts() {
    let mut from_file = song();
    from_file.track.tags.key = Some("G#m".into());

    assert!(keeps(&wanting_key("1A"), &from_file));
}

#[test]
fn words_that_are_no_key_match_none() {
    let mut unread = song();
    unread.track.tags.key = Some("atonal".into());

    assert!(!keeps(&wanting_key("1A"), &unread));
}

#[test]
fn a_chosen_key_reads_as_the_settings_say() {
    let filters = wanting_key("8A");
    let words = |notation| filters.words(FilterKind::Key, &FittedTo::NOTHING, notation);

    assert_eq!(words(KeyNotation::Camelot), "8A");
    assert_eq!(words(KeyNotation::Musical), "Am");
    assert_eq!(words(KeyNotation::Both), "8A Am");
}

fn keys_blending_with(songs: &[&ListedTrack]) -> Vec<String> {
    let filters = filters(|filters| filters.key = KeyFilter::Blends);
    let fitted = FittedTo::songs(songs);
    MusicalKey::all()
        .map(MusicalKey::camelot)
        .filter(|key| filters.keeps(&in_key(key), &fitted, &HashSet::new()))
        .collect()
}

#[test]
fn blending_keys_are_the_same_and_those_beside_it_on_the_wheel() {
    assert_eq!(
        keys_blending_with(&[&in_key("8A")]),
        ["7A", "8A", "8B", "9A"]
    );
}

#[test]
fn between_two_songs_a_key_must_blend_with_both() {
    assert_eq!(
        keys_blending_with(&[&in_key("8A"), &in_key("9A")]),
        ["8A", "9A"]
    );
}

#[test]
fn blending_keys_narrow_nothing_without_a_key_to_blend_with() {
    let filters = filters(|filters| filters.key = KeyFilter::Blends);

    for fitted in [
        FittedTo::songs(&[]),
        FittedTo::songs(&[&song()]),
        FittedTo::songs(&[&in_key("8A"), &song()]),
    ] {
        assert!(filters.keeps(&in_key("3B"), &fitted, &HashSet::new()));
        assert!(!filters.is_on(&fitted));
    }
}

// ── BPM ─────────────────────────────────────────────────────────────────

#[test]
fn a_range_includes_both_its_ends() {
    let filters = within(Some(95), Some(105));

    for (bpm, kept) in [
        (94.0, false),
        (95.0, true),
        (100.0, true),
        (105.0, true),
        (106.0, false),
    ] {
        assert_eq!(keeps(&filters, &at_bpm(bpm)), kept, "{bpm}");
    }
}

#[test]
fn a_range_compares_the_bpm_as_shown() {
    let filters = within(Some(95), Some(105));

    assert!(keeps(&filters, &at_bpm(105.4)));
    assert!(!keeps(&filters, &at_bpm(105.6)));
}

#[test]
fn an_end_left_empty_is_open() {
    let mut fast = within(Some(120), None);
    fast.bpm.count_half_and_double(false);

    assert!(keeps(&fast, &at_bpm(180.0)));
    assert!(!keeps(&fast, &at_bpm(119.0)));
    assert!(keeps(&within(None, Some(90)), &at_bpm(46.0)));
}

#[test]
fn a_range_the_wrong_way_round_is_turned_round() {
    assert_eq!(within(Some(105), Some(95)), within(Some(95), Some(105)));
}

#[test]
fn a_range_with_no_end_is_any_bpm() {
    let filters = within(None, None);

    assert!(!filters.is_on(&FittedTo::NOTHING));
    assert!(keeps(&filters, &song()));
}

#[test]
fn half_and_double_time_count_until_turned_off() {
    let mut filters = within(Some(95), Some(105));
    assert!(keeps(&filters, &at_bpm(50.0)));
    assert!(keeps(&filters, &at_bpm(200.0)));

    filters.bpm.count_half_and_double(false);

    assert!(!keeps(&filters, &at_bpm(50.0)));
    assert!(!keeps(&filters, &at_bpm(200.0)));
}

#[test]
fn a_song_without_a_number_is_in_no_range() {
    let filters = within(Some(1), None);

    assert!(!keeps(&filters, &song()));
    assert!(!keeps(&filters, &with_no_steady_tempo()));
}

#[test]
fn no_steady_tempo_keeps_only_songs_shown_so() {
    let filters = filters(|filters| filters.bpm.choose(BpmChoice::NoSteadyTempo));

    assert!(keeps(&filters, &with_no_steady_tempo()));
    assert!(!keeps(&filters, &song()));
    assert!(!keeps(&filters, &at_bpm(100.0)));
}

fn close() -> SongFilters {
    filters(|filters| {
        filters.bpm.choose(BpmChoice::Close);
        filters.bpm.count_half_and_double(false);
    })
}

#[test]
fn close_is_within_six_in_a_hundred() {
    let fitted = FittedTo::songs(&[&at_bpm(96.0)]);
    let kept = |bpm| close().keeps(&at_bpm(bpm), &fitted, &HashSet::new());

    assert_eq!(close().bpm.words(&fitted), "90–102");
    assert!(kept(90.0) && kept(102.0));
    assert!(!kept(89.0) && !kept(103.0));
}

#[test]
fn between_two_songs_a_bpm_must_be_close_to_both() {
    let fitted = FittedTo::songs(&[&at_bpm(96.0), &at_bpm(100.0)]);
    let kept = |bpm| close().keeps(&at_bpm(bpm), &fitted, &HashSet::new());

    assert_eq!(close().bpm.words(&fitted), "94–102");
    assert!(kept(94.0));
    assert!(!kept(93.0) && !kept(104.0));
}

#[test]
fn close_to_two_songs_far_apart_names_both_ranges() {
    let fitted = FittedTo::songs(&[&at_bpm(96.0), &at_bpm(120.0)]);

    assert_eq!(close().bpm.words(&fitted), "90–102, 113–127");
}

#[test]
fn close_narrows_nothing_without_a_bpm_to_be_close_to() {
    for fitted in [
        FittedTo::songs(&[]),
        FittedTo::songs(&[&with_no_steady_tempo()]),
        FittedTo::songs(&[&at_bpm(96.0), &song()]),
    ] {
        assert!(close().keeps(&at_bpm(180.0), &fitted, &HashSet::new()));
        assert!(!close().is_on(&fitted));
    }
}

// ── Intensity, length and sets ──────────────────────────────────────────

#[test]
fn a_level_keeps_only_songs_at_it() {
    let filters = filters(|filters| filters.intensity = IntensityLevel::new(3));

    assert!(keeps(&filters, &at_intensity(30.0)));
    assert!(!keeps(&filters, &at_intensity(50.0)));
    assert!(!keeps(&filters, &song()));
}

#[test]
fn exactly_four_and_seven_minutes_are_four_to_seven() {
    let filters = wanting_length(LengthFilter::From4To7);

    for (seconds, kept) in [(239.0, false), (240.0, true), (420.0, true), (421.0, false)] {
        assert_eq!(keeps(&filters, &lasting(seconds)), kept, "{seconds}");
    }
}

#[test]
fn shorter_and_longer_songs_are_under_four_and_over_seven() {
    assert!(keeps(
        &wanting_length(LengthFilter::Under4),
        &lasting(239.0)
    ));
    assert!(keeps(&wanting_length(LengthFilter::Over7), &lasting(421.0)));
}

#[test]
fn a_song_of_unknown_length_is_of_no_length() {
    for length in LengthFilter::ALL {
        assert!(!keeps(&wanting_length(length), &song()));
    }
}

#[test]
fn not_in_a_set_leaves_out_the_songs_given() {
    let filters = filters(|filters| filters.not_in_a_set = true);

    assert!(!filters.keeps(&song(), &FittedTo::NOTHING, &HashSet::from([TrackId(1)])));
    assert!(filters.keeps(&song(), &FittedTo::NOTHING, &HashSet::from([TrackId(2)])));
}

// ── Tags ────────────────────────────────────────────────────────────────

fn flowing() -> ListedTrack {
    with_fit(song(), "FLOWING", 4)
}

fn flowing_and_piano() -> SongFilters {
    filters(|filters| {
        filters.tags.choose_personal("FLOWING");
        filters.tags.choose_sound("piano");
    })
}

#[test]
fn a_song_needs_all_the_chosen_tags() {
    let filters = flowing_and_piano();

    assert!(keeps(&filters, &sounding(flowing(), "piano")));
    assert!(!keeps(&filters, &flowing()));
    assert!(!keeps(&filters, &sounding(song(), "piano")));
}

#[test]
fn any_of_the_chosen_tags_is_enough_when_asked_for() {
    let mut filters = flowing_and_piano();
    filters.tags.match_by(TagMatch::Any);

    assert!(keeps(&filters, &flowing()));
    assert!(keeps(&filters, &sounding(song(), "piano")));
    assert!(!keeps(&filters, &song()));
}

#[test]
fn a_song_has_a_tag_when_partly_but_not_when_suggested() {
    let filters = filters(|filters| filters.tags.choose_personal("FLOWING"));

    assert!(keeps(&filters, &with_fit(song(), "FLOWING", 3)));
    assert!(!keeps(&filters, &with_suggestion(song(), "FLOWING")));
}

#[test]
fn no_personal_tag_combines_with_a_sound_tag() {
    let filters = filters(|filters| {
        filters.tags.choose_no_personal_tag();
        filters.tags.choose_sound("piano");
    });

    assert!(keeps(&filters, &sounding(song(), "piano")));
    assert!(!keeps(&filters, &sounding(flowing(), "piano")));
    assert!(!keeps(&filters, &song()));
}

#[test]
fn a_song_answered_no_or_only_suggested_has_no_personal_tag() {
    let filters = filters(|filters| filters.tags.choose_no_personal_tag());

    assert!(keeps(&filters, &with_fit(song(), "FLOWING", 1)));
    assert!(keeps(&filters, &with_suggestion(song(), "FLOWING")));
}

#[test]
fn no_personal_tag_and_a_personal_tag_turn_each_other_off() {
    let mut tags = TagFilter::default();
    tags.choose_personal("FLOWING");

    tags.choose_no_personal_tag();
    assert!(!tags.has_personal("FLOWING"));

    tags.choose_personal("FLOWING");
    assert!(!tags.wants_no_personal_tag());
}

#[test]
fn choosing_a_chosen_tag_drops_it() {
    let mut tags = TagFilter::default();
    tags.choose_sound("piano");

    tags.choose_sound("piano");

    assert!(!tags.is_on());
}

#[test]
fn several_tags_read_as_the_first_and_a_count() {
    assert_eq!(flowing_and_piano().tags.words(), "FLOWING +1");
}

#[test]
fn a_long_tag_is_shortened() {
    let mut tags = TagFilter::default();
    tags.choose_sound("hand percussion");

    assert_eq!(tags.words(), "hand percus…");
}
