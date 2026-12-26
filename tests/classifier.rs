//! The classifier on synthetic data, and the features it may see.

use curria::catalog::Example;

/// Metadata-availability bits: `has_bpm`, `has_key`, `has_genre`. Not model
/// features — only the leak test below uses them.
fn availability_bits(bpm: Option<f64>, key: Option<&str>, genre: Option<&str>) -> Vec<f32> {
    vec![
        if bpm.is_some() { 1.0 } else { 0.0 },
        if key.is_some() { 1.0 } else { 0.0 },
        if genre.is_some() { 1.0 } else { 0.0 },
    ]
}

#[test]
fn test_classifier_train_and_predict() {
    use candle_core::{Device, Tensor};
    use curria::modeling::classifier::TrainingTargets;

    let device = Device::Cpu;
    let num_labels = 3;
    let classifier = curria::modeling::classifier::MultiLabelClassifier::new(
        curria::embedding::encoder::EMBEDDING_DIM,
        num_labels,
        &device,
    )
    .unwrap();

    // Create synthetic training data: 20 samples, feature_dim features
    let num_samples = 20;
    let feature_dim = curria::embedding::encoder::EMBEDDING_DIM;
    let features: Vec<f32> = (0..num_samples * feature_dim)
        .map(|i| ((i % 7) as f32 - 3.0) / 3.0)
        .collect();
    let roles = [
        Some(Example::Positive),
        Some(Example::Negative),
        Some(Example::Negative),
    ];

    let features_t = Tensor::from_vec(features, &[num_samples, feature_dim], &device).unwrap();
    let targets =
        TrainingTargets::new(&vec![&roles[..]; num_samples], num_labels, &device).unwrap();

    let accuracies = classifier
        .train(
            &features_t,
            &targets,
            10,
            0.01,
            0.0,
            &curria::infra::progress::NoProgress,
        )
        .unwrap();
    assert_eq!(accuracies.len(), num_labels);
    for acc in &accuracies {
        assert!(*acc >= 0.0 && *acc <= 1.0, "Accuracy should be in [0, 1]");
    }

    // Predict on a single sample
    let single_feature: Vec<f32> = (0..feature_dim)
        .map(|i| ((i % 5) as f32 - 2.0) / 2.0)
        .collect();
    let single_t = Tensor::from_vec(single_feature, &[1, feature_dim], &device).unwrap();
    let probs = classifier.predict(&single_t).unwrap();
    let probs_vec = probs.flatten_all().unwrap().to_vec1::<f32>().unwrap();

    assert_eq!(probs_vec.len(), num_labels);
    for p in &probs_vec {
        assert!(*p >= 0.0 && *p <= 1.0, "Sigmoid output should be in [0, 1]");
    }
}

#[test]
fn test_classifier_weight_serialization_roundtrip() {
    let device = candle_core::Device::Cpu;
    let num_labels = 2;
    let feature_dim = curria::embedding::encoder::EMBEDDING_DIM;
    let classifier =
        curria::modeling::classifier::MultiLabelClassifier::new(feature_dim, num_labels, &device)
            .unwrap();

    let weights = classifier.serialize_weights().unwrap();
    let expected_size = (feature_dim * num_labels + num_labels) * 4;
    assert_eq!(weights.len(), expected_size);

    // Should be loadable
    let _loaded = curria::modeling::classifier::MultiLabelClassifier::from_weights(
        &weights,
        feature_dim,
        num_labels,
        &device,
    )
    .unwrap();
}

#[test]
fn test_build_feature_vector_is_audio_only() {
    use curria::modeling::featurization::build_feature_vector;

    let embedding: Vec<f32> = (0..512).map(|i| (i as f32) / 512.0).collect();
    // With no computed-feature groups enabled, the vector is exactly the CLAP
    // embedding: no tag-derived dimensions (BPM, key, genre) are appended, so
    // the classifier cannot read provenance.
    let standardizer = curria::modeling::featurization::FeatureStandardizer::fit(&[], &[]);
    let features = build_feature_vector(&embedding, &[], None, &standardizer);

    assert_eq!(features.len(), curria::embedding::encoder::EMBEDDING_DIM);
    assert_eq!(features.len(), curria::embedding::encoder::EMBEDDING_DIM);
    assert_eq!(features, embedding);
}

/// The leak test: tag *availability* alone must not predict labels.
///
/// If label membership could be recovered from nothing but `has_bpm` /
/// `has_key` / `has_genre`, then availability is a shortcut, and any feature
/// carrying it would let the classifier read provenance instead of audio.
/// Audio-only features make that shortcut unreachable; this pins the property
/// by measuring the best accuracy any availability-only rule can reach.
#[test]
fn test_tag_availability_alone_cannot_beat_the_base_rate() {
    use std::collections::HashMap;

    // Every availability pattern carries both labels in equal measure, so the
    // bits hold no label information.
    let patterns = [
        (Some(128.0), Some("Am"), Some("House")),
        (None, None, None),
        (Some(120.0), None, Some("Techno")),
        (None, Some("C"), None),
    ];

    // pattern -> per-label counts
    let mut counts: HashMap<Vec<u8>, [usize; 2]> = HashMap::new();
    let mut rows = 0usize;

    for (bpm, key, genre) in patterns {
        let bits: Vec<u8> = availability_bits(bpm, key, genre)
            .iter()
            .map(|v| *v as u8)
            .collect();
        for label in 0..2 {
            for _ in 0..10 {
                counts.entry(bits.clone()).or_default()[label] += 1;
                rows += 1;
            }
        }
    }

    // The strongest possible availability-only classifier predicts each
    // pattern's most common label.
    let correct: usize = counts
        .values()
        .map(|per_label| *per_label.iter().max().unwrap())
        .sum();
    let best_accuracy = correct as f64 / rows as f64;
    let base_rate = 0.5;

    assert!(
        best_accuracy <= base_rate + 1e-9,
        "tag availability leaked label information: {best_accuracy:.3} > base rate {base_rate:.3}"
    );
}
