use anyhow::{Context, Result, bail};
use candle_core::Tensor;
use std::collections::HashMap;
use std::path::Path;

use crate::analyzer::ANALYZER_VERSION;
use crate::classifier::{DEFAULT_WEIGHT_DECAY, MultiLabelClassifier};
use crate::embeddings::{ClapTextEncoder, cosine_similarity, detect_device};
use crate::eval::{self, EvalSample};
use crate::featurization::{FeatureStandardizer, RETAINED_GROUPS, build_feature_vector};
use crate::store::Store;

/// Run the train command.
pub fn run(
    store: &Store,
    labels_csv: Option<&Path>,
    label_dir: Option<&Path>,
    epochs: usize,
    learning_rate: f64,
    zero_shot_baseline: bool,
) -> Result<()> {
    // Step 1: Discover labels
    let label_assignments = if let Some(csv_path) = labels_csv {
        load_labels_from_csv(csv_path)?
    } else if let Some(dir) = label_dir {
        discover_labels_from_folders(dir)?
    } else {
        // Try to use manual labels from the database
        load_labels_from_db(store)?
    };

    if label_assignments.is_empty() {
        bail!("No labeled tracks found. Label tracks using folder structure, CSV, or manual labels.");
    }

    // Build label index
    let mut label_names: Vec<String> = label_assignments
        .values()
        .flat_map(|labels| labels.iter().cloned())
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    label_names.sort();

    let num_labels = label_names.len();
    eprintln!("Discovered {} labels: {:?}", num_labels, label_names);

    // Check minimum examples per label
    let mut label_counts: HashMap<&str, usize> = HashMap::new();
    for labels in label_assignments.values() {
        for label in labels {
            *label_counts.entry(label.as_str()).or_default() += 1;
        }
    }

    for name in &label_names {
        let count = label_counts.get(name.as_str()).unwrap_or(&0);
        if *count < 20 {
            eprintln!(
                "Warning: label '{}' has only {} examples. Consider labeling more tracks for better accuracy.",
                name, count
            );
        }
    }

    // Step 2: Store manual labels in DB
    let all_tracks = store.get_all_tracks(None)?;
    let track_ids: HashMap<&str, i64> = all_tracks
        .iter()
        .map(|t| (t.path.as_str(), t.id))
        .collect();
    for (path, labels) in &label_assignments {
        if let Some(&track_id) = track_ids.get(path.as_str()) {
            for label in labels {
                store.upsert_label(track_id, label, "manual", 1.0)?;
            }
        }
    }

    // Step 3: Load embeddings for labeled tracks
    let labeled_tracks = store.get_labeled_tracks()?;
    if labeled_tracks.is_empty() {
        bail!("No labeled tracks have embeddings. Run 'curria ingest' first.");
    }

    // Check for missing embeddings
    let mut missing_embeddings = 0;
    let mut missing_features = 0;
    let mut labels_matrix: Vec<Vec<f32>> = Vec::new();
    // Held-out evaluation needs the confounding variables alongside each
    // sample, so they are collected here rather than re-derived later. The
    // sample carries the *ingredients* of a feature vector: standardization
    // statistics cannot be fit until after the split (D5), so no vector is
    // built here.
    let mut eval_samples: Vec<EvalSample> = Vec::new();

    for (track, track_labels) in &labeled_tracks {
        let embedding = match store.get_embedding(track.id)? {
            Some(e) => e,
            None => {
                missing_embeddings += 1;
                continue;
            }
        };

        // Audio only: no tag-derived values enter the feature vector.
        let computed = store.get_audio_features(track.id)?;
        if computed.is_none() {
            missing_features += 1;
        }

        // Build multi-hot label vector
        let mut label_vec = vec![0.0f32; num_labels];
        for lbl in track_labels {
            if lbl.source == "manual" {
                if let Some(idx) = label_names.iter().position(|n| *n == lbl.label) {
                    label_vec[idx] = 1.0;
                }
            }
        }
        labels_matrix.push(label_vec.clone());

        eval_samples.push(EvalSample {
            embedding,
            computed,
            labels: label_vec,
            format: eval::format_of_path(&track.path),
            duration_secs: track.duration_secs,
        });
    }

    if missing_embeddings > 0 {
        eprintln!(
            "Warning: {} labeled tracks are missing embeddings. Run 'curria ingest' first.",
            missing_embeddings
        );
        if eval_samples.is_empty() {
            bail!("No labeled tracks have embeddings. Run 'curria ingest' first.");
        }
    }

    // A missing analysis row is a coverage failure, not a kind of track: it is
    // reported so it can be fixed, and its computed block reads as all-zero
    // rather than being filled from the tracks that do have one.
    if missing_features > 0 {
        eprintln!(
            "Warning: {} labeled tracks have no computed audio features and will \
             train on their embedding alone. Run 'curria analyze'.",
            missing_features
        );
    }

    let num_samples = eval_samples.len();
    eprintln!("Training on {} labeled tracks with embeddings", num_samples);

    // Step 4: Zero-shot baseline (optional)
    if zero_shot_baseline {
        run_zero_shot_baseline(store, &label_names)?;
    }

    // Step 5: Train classifier
    let device = detect_device()?;

    // Held-out, stratified evaluation on a fixed split. Reported before the
    // production model is fit on all data, because the number that matters is
    // the one measured on data the model never saw.
    match eval::train_and_evaluate(
        &eval_samples,
        num_labels,
        &label_names,
        RETAINED_GROUPS,
        epochs,
        learning_rate,
        &device,
    ) {
        Ok(report) => {
            report.print("Held-out evaluation (audio-only features):");
            println!(
                "\n  Note: this is a held-out number, not the in-sample training\n  \
                 accuracy reported below. A lower value than a previous\n  \
                 in-sample figure is not a regression — it is the first\n  \
                 measurement that excludes provenance shortcuts."
            );
        }
        Err(e) => eprintln!("\nSkipping held-out evaluation: {e}"),
    }

    // The shipped model is fit on every labeled track, so its standardization
    // statistics are fit on every labeled track too: the two must describe the
    // same data. The held-out numbers above come from the split fit, which is
    // where leakage would matter and where it is prevented.
    let training: Vec<crate::analysis::AudioFeatures> = eval_samples
        .iter()
        .filter_map(|s| s.computed.clone())
        .collect();
    let standardizer = FeatureStandardizer::fit(RETAINED_GROUPS, &training);

    let features_flat: Vec<f32> = eval_samples
        .iter()
        .flat_map(|s| build_feature_vector(&s.embedding, s.computed.as_ref(), &standardizer))
        .collect();
    let labels_flat: Vec<f32> = labels_matrix.into_iter().flatten().collect();

    let feature_dim = features_flat.len() / num_samples;
    let classifier = MultiLabelClassifier::new(feature_dim, num_labels, &device)?;
    let features_tensor =
        Tensor::from_vec(features_flat, &[num_samples, feature_dim], &device)?;
    let labels_tensor =
        Tensor::from_vec(labels_flat, &[num_samples, num_labels], &device)?;

    let accuracies = classifier.train(&features_tensor, &labels_tensor, epochs, learning_rate, DEFAULT_WEIGHT_DECAY)?;

    // Step 6: Save model
    let weights = classifier.serialize_weights()?;
    let label_map = serde_json::json!(label_names);
    // The transform is saved with the weights: applied statistics and learned
    // weights are one artefact, and reuniting them at load time is the only
    // way `classify` can reproduce what training measured.
    let feature_stats = serde_json::to_string(&standardizer)?;
    store.save_model(&label_map, &weights, ANALYZER_VERSION, Some(&feature_stats))?;

    // Step 7: Print summary
    println!("\nTraining Summary:");
    println!("{:<20} {:>10} {:>12}", "Label", "Examples", "Accuracy");
    println!("{:-<44}", "");
    for (i, name) in label_names.iter().enumerate() {
        let count = label_counts.get(name.as_str()).unwrap_or(&0);
        let acc = accuracies.get(i).unwrap_or(&0.0);
        println!("{:<20} {:>10} {:>11.1}%", name, count, acc * 100.0);
    }

    println!(
        "\nNote: the accuracies above are in-sample (measured on the training\n\
         data itself). Use the held-out evaluation for real performance."
    );

    println!(
        "\nModel saved to database (analyzer version {ANALYZER_VERSION}, \
         {} embedding + {} computed feature dimensions over {} tracks with analysis).",
        crate::embeddings::EMBEDDING_DIM,
        standardizer.dim(),
        standardizer.fit_n,
    );

    Ok(())
}

fn load_labels_from_csv(path: &Path) -> Result<HashMap<String, Vec<String>>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read labels CSV: {}", path.display()))?;

    let mut assignments: HashMap<String, Vec<String>> = HashMap::new();

    for line in content.lines().skip(1) {
        // Skip header
        let parts = split_csv_line(line);
        if parts.len() >= 2 {
            let track_path = parts[0].clone();
            let labels: Vec<String> = parts[1..]
                .iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect();
            if !track_path.is_empty() && !labels.is_empty() {
                assignments.insert(track_path, labels);
            }
        }
    }

    Ok(assignments)
}

/// Split a CSV line on commas, honouring double-quoted fields so that file
/// paths containing commas survive intact.
fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                // Escaped quote inside a quoted field.
                current.push('"');
                chars.next();
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                fields.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(c),
        }
    }
    fields.push(current.trim().to_string());

    fields
}

fn discover_labels_from_folders(dir: &Path) -> Result<HashMap<String, Vec<String>>> {
    let mut assignments: HashMap<String, Vec<String>> = HashMap::new();

    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("Failed to read label directory: {}", dir.display()))?;

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            let label = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();

            if label.is_empty() || label.starts_with('.') {
                continue;
            }

            // Recursively find audio files in this label folder
            for track_path in find_audio_files(&path)? {
                assignments
                    .entry(track_path)
                    .or_default()
                    .push(label.clone());
            }
        }
    }

    Ok(assignments)
}

fn find_audio_files(dir: &Path) -> Result<Vec<String>> {
    let mut files = Vec::new();
    let extensions = ["mp3", "wav", "aiff", "aif", "flac", "m4a"];

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            files.extend(find_audio_files(&path)?);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if extensions.contains(&ext.to_lowercase().as_str()) {
                files.push(path.to_string_lossy().to_string());
            }
        }
    }

    Ok(files)
}

fn load_labels_from_db(store: &Store) -> Result<HashMap<String, Vec<String>>> {
    let labeled = store.get_labeled_tracks()?;
    let mut assignments: HashMap<String, Vec<String>> = HashMap::new();

    for (track, labels) in labeled {
        let manual_labels: Vec<String> = labels
            .into_iter()
            .filter(|l| l.source == "manual")
            .map(|l| l.label)
            .collect();
        if !manual_labels.is_empty() {
            assignments.insert(track.path, manual_labels);
        }
    }

    Ok(assignments)
}

fn run_zero_shot_baseline(store: &Store, label_names: &[String]) -> Result<()> {
    eprintln!("\nComputing zero-shot baseline...");

    let device = detect_device()?;
    let text_encoder = ClapTextEncoder::new(&device)?;

    // Encode label names as text queries
    let label_embeddings: Vec<Vec<f32>> = label_names
        .iter()
        .map(|name| text_encoder.encode_text(name))
        .collect::<Result<Vec<_>>>()?;

    // Load all embeddings
    let labeled_tracks = store.get_labeled_tracks()?;

    let mut correct_per_label = vec![0usize; label_names.len()];
    let mut total_per_label = vec![0usize; label_names.len()];

    for (track, labels) in &labeled_tracks {
        if let Some(audio_emb) = store.get_embedding(track.id)? {
            // Find the most similar label via cosine similarity
            let mut best_idx = 0;
            let mut best_sim = f32::NEG_INFINITY;

            for (idx, label_emb) in label_embeddings.iter().enumerate() {
                let sim = cosine_similarity(&audio_emb, label_emb);
                if sim > best_sim {
                    best_sim = sim;
                    best_idx = idx;
                }
            }

            for label in labels {
                if label.source == "manual" {
                    if let Some(label_idx) = label_names.iter().position(|n| *n == label.label) {
                        total_per_label[label_idx] += 1;
                        if label_idx == best_idx {
                            correct_per_label[label_idx] += 1;
                        }
                    }
                }
            }
        }
    }

    println!("\nZero-Shot Baseline:");
    println!("{:<20} {:>12}", "Label", "Accuracy");
    println!("{:-<34}", "");
    for (i, name) in label_names.iter().enumerate() {
        let acc = if total_per_label[i] > 0 {
            correct_per_label[i] as f64 / total_per_label[i] as f64
        } else {
            0.0
        };
        println!("{:<20} {:>11.1}%", name, acc * 100.0);
    }

    Ok(())
}
