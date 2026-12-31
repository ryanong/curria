//! Describing a sound: every song from most to least alike with a line to
//! start from, and nothing tagged. Text encoding is stood in for, so these run
//! without the models.

mod support;

use anyhow::Result;
use curria::catalog::{Fit, TrackId, TrackMetadata};
use curria::sound_tags::vocabulary::Vocabulary;
use curria::{
    AlikeSong, FindSound, FoundSound, Library, SoundSongs, UnreadableWords, UnusableName,
};
use support::{store_chunks, test_library};

/// Every phrase points along the first axis, except one the model cannot read.
fn encode(text: &str) -> Result<Vec<f32>> {
    if text == "海の歌" {
        return Err(UnreadableWords { text: text.into() }.into());
    }
    Ok(vec![1.0, 0.0])
}

fn unheard_song(library: &Library, name: &str) -> TrackId {
    let metadata = TrackMetadata {
        path: format!("/music/{name}.mp3"),
        title: Some(name.into()),
        ..Default::default()
    };
    library.catalog().upsert_track(&metadata).unwrap()
}

/// A song this alike to every phrase, from 0 to 1.
fn song(library: &Library, name: &str, likeness: f32) -> TrackId {
    let id = unheard_song(library, name);
    let rest = (1.0 - likeness * likeness).sqrt();
    store_chunks(library, id, &[(0.0, vec![likeness, rest])]);
    id
}

fn find(library: &Library, phrase: &str) -> FoundSound {
    library.find_sound().run(phrase, &encode).unwrap()
}

fn songs_of(found: FoundSound) -> SoundSongs {
    match found {
        FoundSound::Songs(songs) => songs,
        other => panic!("expected songs, found {other:?}"),
    }
}

fn ids(songs: &[AlikeSong]) -> Vec<TrackId> {
    songs.iter().map(|song| song.track_id).collect()
}

fn suggesting<'a>(library: &'a Library, text: &str, threshold: f32) -> FindSound<'a> {
    let file = format!("[[term]]\ntext = \"{text}\"\nthreshold = {threshold}");
    FindSound::with_vocabulary(library.db(), Vocabulary::parse(&file).unwrap())
}

// ── The songs ───────────────────────────────────────────────────────────

#[test]
fn every_heard_song_is_listed_most_alike_first() {
    let library = test_library();
    let far = song(&library, "far", 0.1);
    let close = song(&library, "close", 0.9);
    unheard_song(&library, "unheard");

    let found = songs_of(find(&library, " singing bowls "));

    assert_eq!(found.phrase, "singing bowls");
    assert_eq!(ids(&found.songs), [close, far]);
    assert!((found.songs[0].likeness - 0.9).abs() < 0.001);
}

#[test]
fn a_hidden_song_is_not_listed() {
    let library = test_library();
    let shown = song(&library, "shown", 0.5);
    let hidden = song(&library, "hidden", 0.9);
    library.catalog().hide(hidden).unwrap();

    let found = songs_of(find(&library, "singing bowls"));

    assert_eq!(ids(&found.songs), [shown]);
}

#[test]
fn describing_a_sound_stores_nothing() {
    let library = test_library();
    song(&library, "close", 0.9);

    find(&library, "singing bowls");

    let stored: i64 = library
        .db()
        .conn()
        .query_row(
            "SELECT (SELECT COUNT(*) FROM sound_tags)
                  + (SELECT COUNT(*) FROM sound_term_embeddings)
                  + (SELECT COUNT(*) FROM pending_genre_writes)",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stored, 0);
}

#[test]
fn a_song_switched_for_the_phrase_before_is_listed_with_its_switch() {
    let library = test_library();
    let waltz = song(&library, "Farewell Waltz", 0.9);
    let new_song = unheard_song(&library, "new");
    let sound_tags = library.sound_tags();
    sound_tags.save("singing bowls", 0.5, &[1.0, 0.0]).unwrap();
    sound_tags.switch("singing bowls", waltz, false).unwrap();
    sound_tags.switch("singing bowls", new_song, true).unwrap();
    sound_tags.remove("singing bowls").unwrap();

    let found = songs_of(find(&library, "singing bowls"));

    assert_eq!(found.songs[0].switch, Some(false));
    assert_eq!(found.unheard_with_sound, 1);
}

#[test]
fn a_saved_sound_tag_is_listed_with_its_own_line() {
    let library = test_library();
    let close = song(&library, "close", 0.9);
    let far = song(&library, "far", 0.1);
    let sound_tags = library.sound_tags();
    sound_tags.save("singing bowls", 0.25, &[1.0, 0.0]).unwrap();

    let found = library.find_sound().of_saved("singing bowls").unwrap();

    assert_eq!(found.threshold, 0.25);
    assert_eq!(ids(&found.songs), [close, far]);
}

// ── Where the line starts ───────────────────────────────────────────────

#[test]
fn a_typed_phrase_starts_with_the_songs_before_likeness_levels_off_above_the_line() {
    let library = test_library();
    for nth in 0..4 {
        song(&library, &format!("bowls {nth}"), 0.9 - 0.02 * nth as f32);
    }
    for nth in 0..96 {
        song(&library, &format!("other {nth}"), 0.3 - 0.002 * nth as f32);
    }

    let found = songs_of(find(&library, "singing bowls"));

    assert_eq!(found.threshold, found.songs[3].likeness);
}

#[test]
fn a_typed_phrase_starts_with_no_song_less_than_20_percent_alike_above_the_line() {
    let library = test_library();
    let levelling_off_after_seven = [0.3, 0.28, 0.19, 0.18, 0.17, 0.16, 0.15, 0.02, 0.02, 0.02];
    for (nth, likeness) in levelling_off_after_seven.into_iter().enumerate() {
        song(&library, &format!("closest {nth}"), likeness);
    }
    for nth in 0..90 {
        song(&library, &format!("other {nth}"), 0.01);
    }

    let found = songs_of(find(&library, "solo piano"));

    assert_eq!(found.threshold, found.songs[1].likeness);
}

#[test]
fn a_phrase_no_song_is_20_percent_alike_starts_below_the_closest() {
    let library = test_library();
    for nth in 0..100 {
        song(&library, &format!("song {nth}"), 0.15 - 0.001 * nth as f32);
    }

    let found = songs_of(find(&library, "solo piano"));

    assert_eq!(found.threshold, found.songs[0].likeness);
}

#[test]
fn in_a_small_library_one_song_starts_above_the_line() {
    let library = test_library();
    song(&library, "close", 0.9);
    song(&library, "far", 0.1);

    let found = songs_of(find(&library, "singing bowls"));

    assert_eq!(found.threshold, found.songs[0].likeness);
}

#[test]
fn a_suggestion_starts_at_the_line_shipped_with_it() {
    let library = test_library();
    song(&library, "close", 0.9);

    let found = suggesting(&library, "piano house", 0.27).run("piano house", &encode);

    assert_eq!(songs_of(found.unwrap()).threshold, 0.27);
}

// ── Without songs ───────────────────────────────────────────────────────

#[test]
fn a_phrase_in_a_script_the_model_cannot_read_is_said_to_be_unreadable() {
    let library = test_library();
    song(&library, "close", 0.9);

    assert_eq!(find(&library, "海の歌"), FoundSound::UnreadableWords);
}

#[test]
fn with_no_song_heard_there_is_nothing_to_compare() {
    let library = test_library();
    unheard_song(&library, "unheard");

    assert_eq!(find(&library, "singing bowls"), FoundSound::NoneHeard);
}

#[test]
fn a_saved_phrase_in_other_capitals_finds_the_sound_tag() {
    let library = test_library();
    song(&library, "close", 0.9);
    let sound_tags = library.sound_tags();
    sound_tags.save("piano house", 0.5, &[1.0, 0.0]).unwrap();

    let found = find(&library, "Piano House");

    assert_eq!(found, FoundSound::Saved("piano house".into()));
}

#[test]
fn a_name_the_sound_tag_could_not_have_is_said_at_once() {
    let library = test_library();
    let close = song(&library, "close", 0.9);
    library
        .labels()
        .assign(close, "Piano", Fit::ASSIGNED)
        .unwrap();

    let found = find(&library, "piano");

    let taken = UnusableName::PersonalTag("Piano".into());
    assert_eq!(found, FoundSound::Unusable(taken));
}

// ── Suggestions ─────────────────────────────────────────────────────────

fn prepare(library: &Library, find_sound: &FindSound) {
    let unprepared = find_sound.unprepared_suggestions().unwrap();
    library.sound_tags().prepare(&unprepared, &encode).unwrap();
}

#[test]
fn a_suggestion_names_its_closest_songs_each_once() {
    let library = test_library();
    song(&library, "far", 0.1);
    let close = song(&library, "close", 0.9);
    let metadata = TrackMetadata {
        path: "/copies/close.mp3".into(),
        title: Some("close".into()),
        ..Default::default()
    };
    let copy = library.catalog().upsert_track(&metadata).unwrap();
    store_chunks(&library, copy, &[(0.0, vec![0.8, 0.6])]);
    let middle = song(&library, "middle", 0.5);
    let find_sound = suggesting(&library, "piano house", 0.27);
    prepare(&library, &find_sound);

    let suggested = find_sound.suggestions().unwrap();

    assert_eq!(suggested.songs_heard, 4);
    assert_eq!(suggested.sounds[0].text, "piano house");
    assert_eq!(suggested.sounds[0].closest[..2], [close, middle]);
}

#[test]
fn a_saved_suggestion_is_no_longer_suggested() {
    let library = test_library();
    song(&library, "close", 0.9);
    let sound_tags = library.sound_tags();
    sound_tags.save("Piano House", 0.5, &[1.0, 0.0]).unwrap();

    let suggested = suggesting(&library, "piano house", 0.27).suggestions();

    assert!(suggested.unwrap().sounds.is_empty());
}

#[test]
fn suggestions_need_no_model_while_no_song_is_heard() {
    let library = test_library();
    unheard_song(&library, "unheard");
    let find_sound = suggesting(&library, "piano house", 0.27);

    let suggested = find_sound.suggestions().unwrap();

    assert!(find_sound.unprepared_suggestions().unwrap().is_empty());
    assert_eq!(suggested.songs_heard, 0);
    assert_eq!(suggested.sounds.len(), 1);
}
