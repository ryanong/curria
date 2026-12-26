//! Choosing what to classify and suggest, and what classifying stores.

mod support;

use candle_core::Device;
use curria::catalog::{Provenance, TrackId};
use curria::embedding::muq_repository::MuqEmbedding;
use curria::modeling::classifier::MultiLabelClassifier;
use curria::modeling::featurization::{EMBEDDING_BLOCK_DIM, FeatureStandardizer, RETAINED_GROUPS};
use curria::modeling::trained_model::TrainedModel;
use curria::{Library, embedding};
use support::{
    features_at, fit, labels_of, row, sample_metadata, store_chunks, store_mean_embedding,
    test_library,
};

/// Classify every track with the latest model, gate disabled.
fn classify(library: &Library, reclassify_all: bool) {
    let options = curria::modeling::classify_tracks::ClassifyOptions {
        reclassify_all,
        disable_gate: true,
        ..Default::default()
    };
    library
        .classify()
        .run(&options, &candle_core::Device::Cpu)
        .unwrap();
}

/// A model in the current layout whose all-zero weights score every label at
/// exactly 0.5.
fn zero_weight_model(labels: &[&str]) -> TrainedModel {
    let standardizer = FeatureStandardizer::fit(RETAINED_GROUPS, &[]);
    let feature_dim = EMBEDDING_BLOCK_DIM + standardizer.dim();
    let weights = vec![0u8; (feature_dim + 1) * labels.len() * 4];
    let head =
        MultiLabelClassifier::from_weights(&weights, feature_dim, labels.len(), &Device::Cpu)
            .unwrap();
    TrainedModel::new(
        labels.iter().map(|l| l.to_string()).collect(),
        head,
        standardizer,
        None,
    )
}

/// Save a model that, with the default 0.5 threshold, predicts every label
/// for every track.
fn save_model_predicting_every_label(library: &Library, labels: &[&str]) -> i64 {
    library.models().save(&zero_weight_model(labels)).unwrap()
}

/// A track with both embeddings and computed features, so classification and
/// suggestion can see it.
fn embedded_track(library: &Library, path: &str) -> TrackId {
    let id = library
        .catalog()
        .upsert_track(&sample_metadata(path))
        .unwrap();
    store_mean_embedding(library, id, &vec![0.1; 512]);
    let muq = MuqEmbedding {
        vector: vec![0.1; 1024],
        window_count: 1,
    };
    library
        .muq_embeddings()
        .write(id, &muq, embedding::MUQ_VERSION)
        .unwrap();
    library
        .features()
        .upsert(id, &features_at(120.0), curria::features::VERSION)
        .unwrap();
    id
}

fn classify_at_threshold(library: &Library, threshold: f64, reclassify_all: bool) {
    let options = curria::modeling::classify_tracks::ClassifyOptions {
        threshold: Some(threshold),
        reclassify_all,
        disable_gate: true,
        ..Default::default()
    };
    library.classify().run(&options, &Device::Cpu).unwrap();
}

#[test]
fn test_store_model_save_and_load() {
    let library = test_library();

    let saved = zero_weight_model(&["house", "techno", "trance"]);

    let model_id = library.models().save(&saved).unwrap();
    assert!(model_id > 0);

    let model = library
        .models()
        .latest(&Device::Cpu)
        .unwrap()
        .expect("Model should exist");

    assert_eq!(model.label_names, saved.label_names);
    assert_eq!(
        model.serialize_weights().unwrap(),
        saved.serialize_weights().unwrap()
    );
    assert_eq!(
        model.analyzer_version,
        embedding::VERSION,
        "models must record the analyzer version they were trained under"
    );
}

#[test]
fn suggestion_candidates_exclude_tracks_rated_for_the_label_either_way() {
    let library = test_library();
    let liked = library
        .catalog()
        .upsert_track(&sample_metadata("/music/liked.mp3"))
        .unwrap();
    let rejected = library
        .catalog()
        .upsert_track(&sample_metadata("/music/rejected.mp3"))
        .unwrap();
    library.catalog().assign(liked, "LYRICAL", fit(5)).unwrap();
    library
        .catalog()
        .assign(rejected, "LYRICAL", fit(1))
        .unwrap();

    let candidates = library.catalog().tracks_without_fit("LYRICAL").unwrap();

    assert!(candidates.iter().all(|t| t.id != liked && t.id != rejected));
}

#[test]
fn suggestion_candidates_include_tracks_labeled_only_with_other_labels() {
    let library = test_library();
    let flowing = library
        .catalog()
        .upsert_track(&sample_metadata("/music/flowing.mp3"))
        .unwrap();
    library.catalog().seed(flowing, "FLOWING").unwrap();

    let candidates = library.catalog().tracks_without_fit("LYRICAL").unwrap();

    assert!(candidates.iter().any(|t| t.id == flowing));
}

#[test]
fn suggestion_candidates_include_tracks_with_an_unrated_suggestion() {
    let library = test_library();
    let guessed = library
        .catalog()
        .upsert_track(&sample_metadata("/music/guessed.mp3"))
        .unwrap();
    library.catalog().suggest(guessed, "LYRICAL").unwrap();

    let candidates = library.catalog().tracks_without_fit("LYRICAL").unwrap();

    assert!(candidates.iter().any(|t| t.id == guessed));
}

#[test]
fn classify_suggests_other_labels_for_a_labeled_track() {
    let library = test_library();
    let flowing = embedded_track(&library, "/music/flowing.mp3");
    library.catalog().seed(flowing, "FLOWING").unwrap();
    save_model_predicting_every_label(&library, &["FLOWING", "LYRICAL"]);

    classify(&library, false);

    assert_eq!(
        labels_of(&library, flowing),
        vec![
            row("FLOWING", Provenance::Original, Some(4)),
            row("LYRICAL", Provenance::Suggested, None),
        ]
    );
}

#[test]
fn classify_does_not_resuggest_a_rejected_label() {
    let library = test_library();
    let track = embedded_track(&library, "/music/track.mp3");
    library.catalog().assign(track, "LYRICAL", fit(1)).unwrap();
    save_model_predicting_every_label(&library, &["LYRICAL"]);

    classify(&library, false);

    assert_eq!(
        labels_of(&library, track),
        vec![row("LYRICAL", Provenance::Assigned, Some(1))]
    );
}

#[test]
fn classify_records_a_score_for_every_label_even_below_threshold() {
    let library = test_library();
    let track = embedded_track(&library, "/music/track.mp3");
    let model_id = save_model_predicting_every_label(&library, &["LYRICAL"]);

    classify_at_threshold(&library, 0.9, false);

    let score = library
        .scores()
        .score(track, "LYRICAL", model_id)
        .unwrap()
        .unwrap();
    assert_eq!(score.score, 0.5);
    assert!(labels_of(&library, track).is_empty());
}

#[test]
fn scoring_coverage_distinguishes_never_scored_from_scored_low() {
    let library = test_library();
    let scored = embedded_track(&library, "/music/scored.mp3");
    let model_id = save_model_predicting_every_label(&library, &["LYRICAL"]);
    classify_at_threshold(&library, 0.9, false);
    let unembedded = library
        .catalog()
        .upsert_track(&sample_metadata("/music/new.mp3"))
        .unwrap();

    let unscored = library
        .scores()
        .unscored_tracks(model_id, "LYRICAL")
        .unwrap();

    assert_eq!(unscored, vec![unembedded]);
    assert!(!unscored.contains(&scored));
}

#[test]
fn a_retrain_keeps_the_earlier_models_scores() {
    let library = test_library();
    let track = embedded_track(&library, "/music/track.mp3");
    let first = save_model_predicting_every_label(&library, &["LYRICAL"]);
    classify(&library, false);
    let second = save_model_predicting_every_label(&library, &["LYRICAL"]);

    classify(&library, false);

    assert!(
        library
            .scores()
            .score(track, "LYRICAL", first)
            .unwrap()
            .is_some()
    );
    assert!(
        library
            .scores()
            .score(track, "LYRICAL", second)
            .unwrap()
            .is_some()
    );
}

#[test]
fn classify_a_second_time_leaves_first_run_rows_unchanged() {
    let library = test_library();
    let track = embedded_track(&library, "/music/track.mp3");
    save_model_predicting_every_label(&library, &["FLOWING", "LYRICAL"]);
    classify(&library, false);
    let after_first_run = labels_of(&library, track);

    classify(&library, false);

    assert_eq!(labels_of(&library, track), after_first_run);
}

#[test]
fn classify_all_withdraws_unrated_suggestions_below_threshold_but_keeps_rated_ones() {
    let library = test_library();
    let track = embedded_track(&library, "/music/track.mp3");
    library.catalog().suggest(track, "FLOWING").unwrap();
    library.catalog().suggest(track, "STILL").unwrap();
    library.catalog().rate(track, "STILL", fit(5)).unwrap();
    save_model_predicting_every_label(&library, &["FLOWING", "STILL"]);

    classify_at_threshold(&library, 0.9, true);

    assert_eq!(
        labels_of(&library, track),
        vec![row("STILL", Provenance::Suggested, Some(5))]
    );
}

#[test]
fn test_end_to_end_import_label_classify_workflow() {
    let library = test_library();

    // 1. Import tracks
    for i in 0..5 {
        library
            .catalog()
            .upsert_track(&sample_metadata(&format!("/music/track_{}.mp3", i)))
            .unwrap();
    }
    assert_eq!(library.catalog().tracks().unwrap().len(), 5);

    // 2. Store synthetic embeddings
    let tracks = library.catalog().tracks().unwrap();
    for track in &tracks {
        let emb: Vec<f32> = (0..512)
            .map(|j| ((track.id().0 * 7 + j) as f32 % 13.0) / 13.0)
            .collect();
        store_mean_embedding(&library, track.id(), &emb);
    }
    assert!(
        library
            .embeddings()
            .tracks_needing_embeddings(embedding::VERSION)
            .unwrap()
            .is_empty()
    );

    // 3. Seed labels on some tracks
    library.catalog().seed(tracks[0].id(), "house").unwrap();
    library.catalog().seed(tracks[1].id(), "house").unwrap();
    library.catalog().seed(tracks[2].id(), "techno").unwrap();

    let labeled = library.catalog().training_set(None).unwrap();
    assert_eq!(labeled.len(), 3);

    // 4. Save a model
    library
        .models()
        .save(&zero_weight_model(&["house", "techno"]))
        .unwrap();

    // 5. Verify model loads
    let model = library.models().latest(&Device::Cpu).unwrap().unwrap();
    assert_eq!(model.label_names, vec!["house", "techno"]);
    assert_eq!(model.analyzer_version, embedding::VERSION);

    // 6. Store suggestions
    library.catalog().suggest(tracks[3].id(), "house").unwrap();
    library.catalog().suggest(tracks[4].id(), "techno").unwrap();

    // 7. Verify filtering
    let house_tracks = library.catalog().tracks_with_label("house").unwrap();
    assert_eq!(house_tracks.len(), 3); // 2 seeded + 1 suggested

    // 8. Withdraw an unrated suggestion
    library
        .catalog()
        .withdraw_unrated_suggestion(tracks[3].id(), "house")
        .unwrap();
    let labels = library.catalog().labels_for(tracks[3].id()).unwrap();
    assert!(labels.is_empty());
}

/// Re-importing richer tags must not disturb an existing classification: tags
/// are not features, so nothing about the audio-derived state can change.
#[test]
fn test_richer_tags_do_not_change_classification() {
    let library = test_library();

    let mut sparse = curria::catalog::TrackMetadata {
        path: "/music/sparse.mp3".to_string(),
        title: Some("Sparse".to_string()),
        ..Default::default()
    };
    let id = library.catalog().upsert_track(&sparse).unwrap();

    let embedding: Vec<f32> = (0..512).map(|i| (i as f32) / 512.0).collect();
    store_chunks(
        &library,
        id,
        &[(0.0, embedding.clone()), (45.0, embedding.clone())],
    );
    library.catalog().suggest(id, "house").unwrap();

    let before_features = {
        let standardizer = curria::modeling::featurization::FeatureStandardizer::fit(&[], &[]);
        curria::modeling::featurization::build_feature_vector(
            &library.embeddings().mean_embedding(id).unwrap().unwrap(),
            &[],
            None,
            &standardizer,
        )
    };
    let before_labels = library.catalog().labels_for(id).unwrap();

    // Re-import with a full tag set, without re-ingesting audio.
    sparse.artist = Some("DJ Test".to_string());
    sparse.album_artist = Some("Various".to_string());
    sparse.composer = Some("Someone".to_string());
    sparse.year = Some(2019);
    sparse.track_number = Some(3);
    sparse.disc_number = Some(1);
    sparse.bpm = Some(126.0);
    sparse.key = Some("Am".to_string());
    sparse.genre = Some("House".to_string());
    let same_id = library.catalog().upsert_track(&sparse).unwrap();
    assert_eq!(same_id, id);

    let after = library.catalog().tracks().unwrap();
    assert_eq!(after[0].tags.year, Some(2019), "new tags must be stored");

    let after_features = {
        let standardizer = curria::modeling::featurization::FeatureStandardizer::fit(&[], &[]);
        curria::modeling::featurization::build_feature_vector(
            &library.embeddings().mean_embedding(id).unwrap().unwrap(),
            &[],
            None,
            &standardizer,
        )
    };
    assert_eq!(
        before_features, after_features,
        "feature vectors must be unaffected by tag changes"
    );

    let after_labels = library.catalog().labels_for(id).unwrap();
    assert_eq!(before_labels, after_labels);
}
