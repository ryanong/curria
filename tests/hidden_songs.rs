//! A song the user hid is not offered anywhere, but keeps all it has and
//! still teaches.

mod support;

use std::collections::BTreeSet;

use anyhow::Result;
use curria::Library;
use curria::browsing::TrackOrder;
use curria::catalog::home::file_genre::write_file_genre;
use curria::catalog::{TrackId, TrackMetadata};
use curria::search::{RankMode, SearchFilters};
use curria::sets::{NextMode, Place};
use curria::sound_tags::membership::SoundTags;
use curria::sound_tags::vocabulary::Vocabulary;
use curria::{SearchOutcome, SoundSong, embedding, features};
use support::{fit, sample_metadata, store_chunks, test_library};

fn song(library: &Library, name: &str) -> TrackId {
    let metadata = TrackMetadata {
        path: format!("/music/{name}.mp3"),
        title: Some(name.into()),
        ..Default::default()
    };
    library.catalog().upsert_track(&metadata).unwrap()
}

fn heard_song(library: &Library, name: &str, embedding: [f32; 2]) -> TrackId {
    let id = song(library, name);
    store_chunks(library, id, &[(0.0, embedding.to_vec())]);
    id
}

fn encode_piano(_: &str) -> Result<Vec<f32>> {
    Ok(vec![1.0, 0.0])
}

/// The sound tag "piano", for songs along the first axis.
fn sound_tags(library: &Library) -> SoundTags<'_> {
    let vocabulary = Vocabulary::parse(
        r#"
        [[term]]
        text = "piano"
        group = "Instruments"
        threshold = 0.5
        "#,
    )
    .unwrap();
    let sound_tags = SoundTags::with_vocabulary(library.db(), vocabulary);
    sound_tags.cache_term_embeddings(&encode_piano).unwrap();
    sound_tags
}

fn ids(songs: &[SoundSong]) -> Vec<TrackId> {
    songs.iter().map(|song| song.track_id).collect()
}

// ── Hiding and showing again ────────────────────────────────────────────

#[test]
fn only_the_song_chosen_is_hidden() {
    let library = test_library();
    let hidden = song(&library, "Love Song");
    song(&library, "Love Song (copy)");

    library.catalog().hide(hidden).unwrap();

    let listed: Vec<TrackId> = library.catalog().hidden().unwrap().into_keys().collect();
    assert_eq!(listed, [hidden]);
}

#[test]
fn a_song_shown_again_is_no_longer_hidden() {
    let library = test_library();
    let love_song = song(&library, "Love Song");
    library.catalog().hide(love_song).unwrap();

    library.catalog().show_again(love_song).unwrap();

    assert!(library.catalog().hidden().unwrap().is_empty());
}

#[test]
fn the_list_of_every_song_marks_the_hidden_one() {
    let library = test_library();
    let hidden = song(&library, "hidden");
    song(&library, "shown");
    library.catalog().hide(hidden).unwrap();

    let listed = library.list_tracks().run(None, TrackOrder::Id).unwrap();

    let marked: Vec<TrackId> = listed
        .iter()
        .filter(|listed| listed.is_hidden())
        .map(|listed| listed.track.id())
        .collect();
    assert_eq!(listed.len(), 2);
    assert_eq!(marked, [hidden]);
}

#[cfg(feature = "playlist-files")]
#[test]
fn a_hidden_song_stays_hidden_after_a_sync() {
    use support::home::{catalog_id, home_root, library_at_home, write_file};
    let root = home_root("hidden-sync");
    write_file(&root.join("Music/love-song.mp3"), "audio");
    let library = library_at_home(&root);
    library.sync().run().unwrap();
    let love_song = catalog_id(&library, "love-song.mp3");
    library.catalog().hide(love_song).unwrap();

    library.sync().run().unwrap();

    assert!(library.catalog().hidden().unwrap().contains_key(&love_song));
}

#[test]
fn a_hidden_song_that_went_missing_returns_hidden() {
    let library = test_library();
    let metadata = sample_metadata("/music/love-song.mp3");
    let love_song = library.catalog().sync_track("1", &metadata).unwrap().id;
    library.catalog().hide(love_song).unwrap();
    library.catalog().mark_absent_except(&[].into()).unwrap();

    library.catalog().sync_track("1", &metadata).unwrap();

    assert!(library.catalog().is_present(love_song).unwrap());
    assert!(library.catalog().hidden().unwrap().contains_key(&love_song));
}

// ── Not offered ─────────────────────────────────────────────────────────

#[test]
fn a_hidden_song_is_not_found_by_search() {
    let library = test_library();
    let shown = heard_song(&library, "shown", [1.0, 0.0]);
    let hidden = heard_song(&library, "hidden", [1.0, 0.0]);
    library.catalog().hide(hidden).unwrap();

    let report = library
        .search()
        .run_with_encoding(
            &encode_piano,
            "piano",
            10,
            &SearchFilters::default(),
            RankMode::MeanPool,
        )
        .unwrap();

    let SearchOutcome::Ranked(hits) = report.outcome else {
        panic!("expected ranked hits");
    };
    let found: Vec<TrackId> = hits.iter().map(|hit| hit.result.track.id()).collect();
    assert_eq!(found, [shown]);
}

#[test]
fn a_hidden_song_is_not_suggested_after_another() {
    let library = test_library();
    let playing = heard_song(&library, "playing", [1.0, 0.0]);
    let shown = heard_song(&library, "shown", [0.9, 0.1]);
    let hidden = heard_song(&library, "hidden", [1.0, 0.0]);
    let mut set = library.sets().create("Friday").unwrap();
    set.place(playing, Place::new(0, 0)).unwrap();
    library.catalog().hide(hidden).unwrap();

    let ranked = library
        .rank_next_songs(&set, playing, NextMode::After)
        .unwrap();

    let ranked: Vec<TrackId> = ranked.iter().map(|song| song.id).collect();
    assert_eq!(ranked, [shown]);
}

#[test]
fn a_hidden_song_is_not_suggested_for_a_personal_tag() {
    let library = test_library();
    let example = heard_song(&library, "example", [1.0, 0.0]);
    let shown = heard_song(&library, "shown", [0.9, 0.1]);
    let hidden = heard_song(&library, "hidden", [1.0, 0.0]);
    library.labels().assign(example, "STILL", fit(5)).unwrap();
    library.catalog().hide(hidden).unwrap();

    let suggestions = library
        .suggest_candidates()
        .one_per_song("STILL", 10)
        .unwrap();

    let offered: Vec<TrackId> = suggestions.candidates.iter().map(|(id, _)| *id).collect();
    assert_eq!(offered, [shown]);
}

#[test]
fn a_hidden_song_is_not_suggested_for_a_sound_tag() {
    let library = test_library();
    let shown = heard_song(&library, "shown", [0.4, 0.917]);
    let hidden = heard_song(&library, "hidden", [0.45, 0.893]);
    library.catalog().hide(hidden).unwrap();

    let near_misses = sound_tags(&library).near_misses("piano", 10).unwrap();

    assert_eq!(ids(&near_misses), [shown]);
}

#[test]
fn a_hidden_song_is_not_among_new_songs() {
    let library = test_library();
    let shown = song(&library, "shown");
    let hidden = song(&library, "hidden");
    library.catalog().hide(hidden).unwrap();

    let unrated = library.list_tracks().unrated().unwrap();

    let unrated: Vec<TrackId> = unrated.iter().map(|listed| listed.track.id()).collect();
    assert_eq!(unrated, [shown]);
}

#[test]
fn a_hidden_songs_guess_is_not_counted_as_waiting() {
    let library = test_library();
    let shown = song(&library, "shown");
    let hidden = song(&library, "hidden");
    library.labels().suggest(shown, "STILL").unwrap();
    library.labels().suggest(hidden, "STILL").unwrap();

    library.catalog().hide(hidden).unwrap();

    assert_eq!(library.labels().unanswered_suggestions().unwrap(), 1);
}

#[test]
fn a_personal_tag_does_not_list_a_hidden_song() {
    let library = test_library();
    let shown = song(&library, "shown");
    let hidden = song(&library, "hidden");
    library.labels().assign(shown, "STILL", fit(5)).unwrap();
    library.labels().assign(hidden, "STILL", fit(5)).unwrap();
    library.catalog().hide(hidden).unwrap();

    let tagged = library.catalog().tracks_with_label("STILL").unwrap();

    let tagged: Vec<TrackId> = tagged.iter().map(|track| track.id()).collect();
    assert_eq!(tagged, [shown]);
}

#[test]
fn a_sound_tag_neither_lists_nor_counts_a_hidden_song() {
    let library = test_library();
    let shown = heard_song(&library, "shown", [1.0, 0.0]);
    let hidden = heard_song(&library, "hidden", [1.0, 0.0]);
    let sound_tags = sound_tags(&library);
    sound_tags.save("piano").unwrap();
    library.catalog().hide(hidden).unwrap();

    let songs = sound_tags.songs("piano").unwrap();
    let terms = sound_tags.terms("piano").unwrap();

    assert_eq!(ids(&songs), [shown]);
    assert_eq!(terms[0].songs, 1);
}

// ── Still worked on ─────────────────────────────────────────────────────

#[test]
fn a_hidden_song_still_teaches() {
    let library = test_library();
    let hidden = song(&library, "hidden");
    library.labels().assign(hidden, "STILL", fit(5)).unwrap();
    library.catalog().hide(hidden).unwrap();

    let training = library.labels().training_set(None).unwrap();

    let taught_by: Vec<TrackId> = training.iter().map(|(source, _)| source.id).collect();
    assert_eq!(taught_by, [hidden]);
}

#[test]
fn a_hidden_song_is_still_analyzed_and_listened_to() {
    let library = test_library();
    let hidden = song(&library, "hidden");
    library.catalog().hide(hidden).unwrap();

    let to_analyze = library
        .features()
        .tracks_needing_features(features::VERSION)
        .unwrap();
    let to_hear = library
        .embeddings()
        .tracks_needing_embeddings(embedding::VERSION)
        .unwrap();

    assert_eq!(to_analyze[0].id, hidden);
    assert_eq!(to_hear[0].id, hidden);
}

#[test]
fn hiding_a_song_keeps_its_sound_tags_and_queues_no_genre_write() {
    let library = test_library();
    let file = std::env::temp_dir().join(format!("curria-hidden-{}.mp3", std::process::id()));
    std::fs::copy("tests/fixtures/audio/tone.mp3", &file).unwrap();
    write_file_genre(&file, "Ambient").unwrap();
    let metadata = TrackMetadata {
        path: file.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let hidden = library.catalog().upsert_track(&metadata).unwrap();
    store_chunks(&library, hidden, &[(0.0, vec![1.0, 0.0])]);
    let sound_tags = sound_tags(&library);
    sound_tags.save("piano").unwrap();
    library.rewrite_genres().run_queued().unwrap();

    library.catalog().hide(hidden).unwrap();
    let changes = sound_tags.refresh().unwrap();

    assert!(changes.iter().all(|change| change.is_empty()));
    assert_eq!(library.rewrite_genres().queued().unwrap(), 0);
    assert_eq!(
        sound_tags.members("piano").unwrap(),
        BTreeSet::from([hidden])
    );
    let _ = std::fs::remove_file(&file);
}
