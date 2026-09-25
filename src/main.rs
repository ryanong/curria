mod analysis;
mod analyzer;
mod audio;
mod classifier;
mod commands;
mod config;
mod dedup;
mod embeddings;
mod eval;
mod featurization;
mod import;
mod mel;
mod readiness;
mod search;
mod store;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

use crate::embeddings::detect_device;
use crate::search::{RankMode, SearchFilters, parse_tempo_range};
use crate::store::Store;

#[derive(Parser)]
#[command(name = "curria", version, about = "DJ music classifier and semantic search")]
struct Cli {
    /// Path to the SQLite database (default: ~/.curria/library.db)
    #[arg(long, global = true)]
    db: Option<PathBuf>,

    /// Path to a TOML config file (default: ~/.curria/config.toml)
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Import tracks from a DJ library or directory
    Import {
        /// Path to Rekordbox XML export
        #[arg(long)]
        rekordbox: Option<PathBuf>,

        /// Path to Traktor NML collection
        #[arg(long)]
        traktor: Option<PathBuf>,

        /// Path to iTunes Music Library XML
        #[arg(long)]
        itunes: Option<PathBuf>,

        /// Directory to scan for audio files (ID3 tags)
        #[arg(long)]
        scan: Option<PathBuf>,
    },

    /// Ingest audio files and compute CLAP embeddings
    Ingest {
        /// Re-embed all tracks, even those with existing embeddings
        #[arg(long)]
        reprocess: bool,

        /// Number of tracks to process concurrently (default: one per 8 cores,
        /// so 2 on a 10-core machine). Each worker adds roughly 1 GB of
        /// resident memory — the first ~1 GB is the base CLAP session.
        #[arg(long, default_value_t = crate::embeddings::default_ingest_jobs())]
        jobs: usize,
    },

    /// Compute audio features (tempo, key, dynamics, spectral shape)
    Analyze {
        /// Recompute features for all tracks, even those already at the
        /// current feature version
        #[arg(long)]
        reprocess: bool,

        /// Number of tracks to analyse concurrently (default: one per core)
        #[arg(long, default_value_t = crate::commands::analyze::default_analyze_jobs())]
        jobs: usize,
    },

    /// Train a multi-label classifier on labeled tracks
    Train {
        /// Directory with subdirectories as label names
        #[arg(value_name = "LABEL_DIR")]
        label_dir: Option<PathBuf>,

        /// Path to CSV file mapping track paths to labels
        #[arg(long)]
        labels: Option<PathBuf>,

        /// Number of training epochs
        #[arg(long, default_value = "100")]
        epochs: usize,

        /// Learning rate
        #[arg(long, default_value = "0.001")]
        lr: f64,

        /// Compute zero-shot baseline before training
        #[arg(long)]
        zero_shot_baseline: bool,
    },

    /// Classify unlabeled tracks using the trained model
    Classify {
        /// Confidence threshold override applied to every label (diagnostic).
        /// When absent, each label uses its own calibrated threshold.
        #[arg(long)]
        threshold: Option<f64>,

        /// Re-classify all tracks, including those with existing predictions
        #[arg(long)]
        all: bool,

        /// Print per-label feature attribution for each classified track
        #[arg(long)]
        explain: bool,

        /// Disable the readiness gate, storing every prediction with ordinary
        /// provenance
        #[arg(long)]
        no_gate: bool,
    },

    /// Report per-label readiness and suggest tracks to label next
    Readiness {
        /// Suggest unlabeled candidates for this label (embedding similarity
        /// to its existing labeled examples; needs no trained model)
        #[arg(long)]
        label: Option<String>,
    },

    /// Semantic search over the library using natural language
    Search {
        /// Natural language search query
        query: String,

        /// Maximum number of results to return
        #[arg(long, default_value = "10")]
        limit: usize,

        /// Filter by label
        #[arg(long)]
        label: Option<String>,

        /// Minimum BPM filter
        #[arg(long)]
        bpm_min: Option<f64>,

        /// Maximum BPM filter
        #[arg(long)]
        bpm_max: Option<f64>,

        /// Filter by musical key (tag-derived)
        #[arg(long)]
        key: Option<String>,

        /// Filter by genre (tag-derived)
        #[arg(long)]
        genre: Option<String>,

        /// Filter by computed tempo: a BPM value (±2%) or MIN-MAX range
        #[arg(long)]
        tempo: Option<String>,

        /// Filter by computed Camelot key (e.g. "8A")
        #[arg(long)]
        camelot: Option<String>,

        /// Minimum computed dynamic range in dB
        #[arg(long)]
        min_dynamics: Option<f64>,

        /// Only tracks with (true) or without (false) a detectable pulse
        #[arg(long)]
        has_pulse: Option<bool>,

        /// Print a grounded explanation of each match's computed features
        #[arg(long)]
        explain: bool,

        /// Rank by the best-matching 10s section instead of the whole track
        #[arg(long)]
        match_section: bool,
    },

    /// List tracks in the library
    List {
        /// Filter by label
        #[arg(long)]
        label: Option<String>,

        /// Sort by field: title, artist, bpm
        #[arg(long)]
        sort: Option<String>,
    },

    /// Detect and report duplicate tracks
    Dedup {
        /// Cosine similarity threshold for near-duplicate detection
        #[arg(long, default_value = "0.97")]
        similarity_threshold: f32,

        /// Interactively confirm which duplicates to remove from DB
        #[arg(long)]
        confirm: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let config = crate::config::load(cli.config.as_deref())?;
    let db_path = cli.db.map(Ok).unwrap_or_else(store::default_db_path)?;
    let store = Store::open(&db_path)?;

    match cli.command {
        Commands::Import {
            rekordbox,
            traktor,
            itunes,
            scan,
        } => {
            commands::import::run(
                &store,
                rekordbox.as_deref(),
                traktor.as_deref(),
                itunes.as_deref(),
                scan.as_deref(),
            )?;
        }

        Commands::Ingest { reprocess, jobs } => {
            let device = detect_device()?;
            commands::ingest::run(&store, &device, reprocess, jobs)?;
        }

        Commands::Analyze { reprocess, jobs } => {
            commands::analyze::run(&store, reprocess, jobs)?;
        }

        Commands::Train {
            label_dir,
            labels,
            epochs,
            lr,
            zero_shot_baseline,
        } => {
            let bar = config.readiness.bar();
            commands::train::run(
                &store,
                labels.as_deref(),
                label_dir.as_deref(),
                epochs,
                lr,
                zero_shot_baseline,
                &bar,
            )?;
        }

        Commands::Classify {
            threshold,
            all,
            explain,
            no_gate,
        } => {
            commands::classify::run(&store, threshold, all, explain, no_gate)?;
        }

        Commands::Readiness { label } => {
            commands::readiness::run(&store, label.as_deref())?;
        }

        Commands::Search {
            query,
            limit,
            label,
            bpm_min,
            bpm_max,
            key,
            genre,
            tempo,
            camelot,
            min_dynamics,
            has_pulse,
            explain,
            match_section,
        } => {
            let tempo = tempo
                .as_deref()
                .map(parse_tempo_range)
                .transpose()?;
            let filters = SearchFilters {
                label,
                bpm_min,
                bpm_max,
                tempo,
                camelot,
                min_dynamics,
                has_pulse,
                key,
                genre,
            };
            let mode = if match_section {
                RankMode::MaxPool
            } else {
                RankMode::MeanPool
            };
            commands::search::run(&store, &query, limit, filters, mode, explain)?;
        }

        Commands::List { label, sort } => {
            commands::list::run(&store, label.as_deref(), sort.as_deref())?;
        }

        Commands::Dedup {
            similarity_threshold,
            confirm,
        } => {
            commands::dedup::run(&store, similarity_threshold, confirm)?;
        }
    }

    Ok(())
}
