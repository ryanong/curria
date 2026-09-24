use anyhow::Result;
use candle_core::Tensor;
use std::collections::HashMap;

use crate::analyzer::ANALYZER_VERSION;
use crate::classifier::{MultiLabelClassifier, build_feature_vector};
use crate::embeddings::detect_device;
use crate::store::Store;

/// Run the classify command.
pub fn run(store: &Store, threshold: f64, all: bool) -> Result<()> {
    // Load the latest trained model
    let model = store
        .get_latest_model()?
        .ok_or_else(|| anyhow::anyhow!("No trained model found. Run 'curria train' first."))?;

    // A model trained on embeddings from an older analyzer cannot be applied
    // to embeddings from the current one: the feature space changed.
    match model.analyzer_version {
        Some(v) if v == ANALYZER_VERSION => {}
        other => {
            anyhow::bail!(
                "The stored model was trained under analyzer version {} but this build uses {}. \
                 Re-run 'curria ingest' then 'curria train'.",
                other
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "unknown (pre-versioning)".to_string()),
                ANALYZER_VERSION
            );
        }
    }

    let label_names: Vec<String> = serde_json::from_value(model.label_map)?;
    let num_labels = label_names.len();

    let device = detect_device()?;
    let classifier = MultiLabelClassifier::from_weights(&model.weights, num_labels, &device)?;

    // Get tracks to classify
    let tracks = if all {
        eprintln!("Re-classifying all tracks...");
        store.get_all_tracks(None)?
    } else {
        store.get_unlabeled_tracks()?
    };

    if tracks.is_empty() {
        println!("No tracks to classify.");
        return Ok(());
    }

    eprintln!("Classifying {} tracks...", tracks.len());

    let mut label_counts: HashMap<String, usize> = HashMap::new();
    let mut classified = 0;

    for track in &tracks {
        let embedding = match store.get_embedding(track.id)? {
            Some(e) => e,
            None => {
                eprintln!(
                    "Warning: No embedding for '{}', skipping. Run 'curria ingest' first.",
                    track.title.as_deref().unwrap_or(&track.path)
                );
                continue;
            }
        };

        let feature_vec = build_feature_vector(&embedding);

        let features = Tensor::from_vec(feature_vec, &[1, crate::classifier::FEATURE_DIM], &device)?;
        let probs = classifier.predict(&features)?;
        let probs_vec = probs.flatten_all()?.to_vec1::<f32>()?;

        // Clear existing predictions if re-classifying
        if all {
            store.delete_predicted_labels(track.id)?;
        }

        // Assign labels above threshold
        for (idx, &conf) in probs_vec.iter().enumerate() {
            if (conf as f64) >= threshold {
                let label = &label_names[idx];
                store.upsert_label(track.id, label, "predicted", conf as f64)?;
                *label_counts.entry(label.clone()).or_default() += 1;
            }
        }

        classified += 1;
    }

    // Print summary
    println!("\nClassification Summary ({} tracks processed):", classified);
    println!("{:<20} {:>10}", "Label", "Tracks");
    println!("{:-<32}", "");

    let mut sorted_labels: Vec<_> = label_counts.iter().collect();
    sorted_labels.sort_by_key(|(name, _)| (*name).clone());

    for (name, count) in sorted_labels {
        println!("{:<20} {:>10}", name, count);
    }

    Ok(())
}
