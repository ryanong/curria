use anyhow::Result;

use crate::catalog::{CatalogRepository, TrackId};
use crate::embedding::encoder::{EMBEDDING_DIM, describe_device, detect_device};
use crate::library::Library;
use crate::modeling::classify_tracks::{ClassifyOptions, ClassifyReport, Gate};

pub fn run(
    library: &Library,
    threshold: Option<f64>,
    all: bool,
    explain: bool,
    disable_gate: bool,
) -> Result<()> {
    let device = detect_device()?;
    eprintln!("{}", describe_device(&device));

    let options = ClassifyOptions {
        threshold,
        reclassify_all: all,
        explain,
        disable_gate,
    };
    let report = library.classify().run(&options, &device)?;
    present(&library.catalog(), &report, all)
}

fn present(catalog: &CatalogRepository, report: &ClassifyReport, all: bool) -> Result<()> {
    if report.legacy_layout {
        eprintln!(
            "Note: model predates feature-layout versioning; treating its layout as the \
             legacy embedding-mean-512 layout."
        );
    }
    if report.uncalibrated {
        eprintln!(
            "Note: this model has no calibrated per-label thresholds; applying the 0.5 default \
             to every label."
        );
    }
    if all {
        eprintln!("Re-classifying all tracks...");
    }
    if report.considered == 0 {
        println!("No tracks to classify.");
        return Ok(());
    }
    eprintln!("Classifying {} tracks...", report.considered);

    for &track_id in &report.missing_embeddings {
        eprintln!(
            "Warning: No embedding for '{}', skipping. Run 'curria ingest' first.",
            title_of(catalog, track_id)?
        );
    }

    print_attributions(catalog, report)?;

    println!(
        "\nClassification Summary ({} tracks processed):",
        report.classified.len()
    );
    println!("{:<20} {:>10}", "Label", "Tracks");
    println!("{:-<32}", "");
    for (name, count) in &report.label_counts {
        println!("{:<20} {:>10}", name, count);
    }

    print_gate(&report.gate);
    Ok(())
}

/// Why each track got each stored label, when attribution was requested.
fn print_attributions(catalog: &CatalogRepository, report: &ClassifyReport) -> Result<()> {
    for track in &report.classified {
        for prediction in &track.stored {
            let Some(attribution) = &prediction.attribution else {
                continue;
            };
            println!(
                "  {} -> {} ({:.2})",
                title_of(catalog, track.track_id)?.chars().take(28).collect::<String>(),
                prediction.label,
                prediction.confidence
            );
            println!(
                "      embedding ({} dims): {:+8.3}",
                EMBEDDING_DIM, attribution.embedding
            );
            for (name, value) in &attribution.top_features {
                println!("      {:<24} {:+8.3}", name, value);
            }
        }
    }
    Ok(())
}

fn print_gate(gate: &Gate) {
    match gate {
        Gate::Disabled => println!(
            "\nReadiness gate disabled: predictions for every label were stored with \
             ordinary provenance."
        ),
        Gate::Unverified => println!(
            "\nLabel readiness is unverified for this model; predictions were stored with \
             ordinary provenance."
        ),
        Gate::Applied { gated } if gated.is_empty() => println!("\nNo labels were gated."),
        Gate::Applied { gated } => {
            println!("\nGated labels (stored as provisional, excluded from default listings):");
            for v in gated {
                println!("  {}: failed {}", v.label, v.failed_criteria.join("; "));
            }
        }
    }
}

/// A track's title, or its path when it has no title tag.
fn title_of(catalog: &CatalogRepository, track_id: TrackId) -> Result<String> {
    Ok(catalog
        .track(track_id)?
        .map(|t| t.display_title().to_string())
        .unwrap_or_default())
}
