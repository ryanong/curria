use anyhow::Result;
use candle_core::Tensor;
use std::collections::HashMap;

use crate::analyzer::ANALYZER_VERSION;
use crate::classifier::MultiLabelClassifier;
use crate::embeddings::{EMBEDDING_DIM, detect_device};
use crate::featurization::{FeatureStandardizer, build_feature_vector};
use crate::store::Store;

/// Run the classify command.
pub fn run(store: &Store, threshold: f64, all: bool, explain: bool) -> Result<()> {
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

    // The transform the weights were trained under is stored alongside them:
    // applying statistics fit on different data would silently change what the
    // model means. A model with no stored statistics predates computed
    // features, and — absent one — its vector is the bare embedding.
    let standardizer: FeatureStandardizer = match &model.feature_stats {
        Some(json) => serde_json::from_str(json)?,
        None => FeatureStandardizer::fit(&[], &[]),
    };
    let feature_dim = EMBEDDING_DIM + standardizer.dim();

    let device = detect_device()?;
    let classifier =
        MultiLabelClassifier::from_weights(&model.weights, feature_dim, num_labels, &device)?;

    // For a linear head, attribution is `weight × value` per feature. The
    // embedding block is not individually interpretable, so it is aggregated;
    // the computed block is named column by column.
    let weights = if explain {
        Some(classifier.linear_weights()?)
    } else {
        None
    };
    let computed_columns = standardizer.columns();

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

        // Audio only, under the exact transform the weights were trained on.
        let computed = store.get_audio_features(track.id)?;
        let feature_vec = build_feature_vector(&embedding, computed.as_ref(), &standardizer);

        let features = Tensor::from_vec(feature_vec.clone(), &[1, feature_dim], &device)?;
        let probs = classifier.predict(&features)?;
        let probs_vec = probs.flatten_all()?.to_vec1::<f32>()?;

        // Clear existing predictions if re-classifying
        if all {
            store.delete_predicted_labels(track.id)?;
        }

        // Assign labels above threshold
        let mut assigned: Vec<(usize, f32)> = Vec::new();
        for (idx, &conf) in probs_vec.iter().enumerate() {
            if (conf as f64) >= threshold {
                let label = &label_names[idx];
                store.upsert_label(track.id, label, "predicted", conf as f64)?;
                *label_counts.entry(label.clone()).or_default() += 1;
                assigned.push((idx, conf));
            }
        }

        // Feature attribution (9.7): why did this track get each label? For a
        // linear head the answer is exact — weight × value per feature — so it
        // is reported as such, with undefined computed features contributing
        // nothing (their vector slot is zero by construction).
        if explain && let Some((weights, _)) = &weights {
            for (label_idx, conf) in assigned {
                let title = track.title.as_deref().unwrap_or(&track.path);
                println!(
                    "  {} -> {} ({:.2})",
                    title.chars().take(28).collect::<String>(),
                    label_names[label_idx],
                    conf
                );

                let row_start = label_idx * feature_dim;
                let embedding_contribution: f32 = (0..EMBEDDING_DIM)
                    .map(|f| weights[row_start + f] * feature_vec[f])
                    .sum();
                println!(
                    "      embedding ({} dims): {:+8.3}",
                    EMBEDDING_DIM, embedding_contribution
                );

                let mut contributions: Vec<(String, f32)> = (0..standardizer.dim())
                    .map(|j| {
                        (
                            computed_columns[j].name.to_string(),
                            weights[row_start + EMBEDDING_DIM + j]
                                * feature_vec[EMBEDDING_DIM + j],
                        )
                    })
                    .filter(|(_, v)| v.abs() > 1e-6)
                    .collect();
                contributions.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap());
                for (name, value) in contributions.iter().take(4) {
                    println!("      {:<24} {:+8.3}", name, value);
                }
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
