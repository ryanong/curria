//! The command-line client: argument parsing, one module per command that
//! invokes its use case and presents the result, and a terminal progress bar.
//! Everything printed by curria is printed from here.

mod analyze;
mod classify;
mod dedup;
mod home;
mod ingest;
mod label;
mod list;
mod playlists;
pub mod presenters;
mod progress;
mod readiness;
mod search;
mod sync;
mod train;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

use crate::catalog::mark_training_playlist::ExistingExamples;
use crate::infra::paths::Paths;
use crate::library::Library;
use crate::search::{RankMode, SearchFilters, parse_tempo_range};

#[derive(Parser)]
#[command(
    name = "curria",
    version,
    about = "DJ music classifier and semantic search"
)]
pub struct Cli {
    /// Path to the SQLite database (default: ~/.curria/library.db)
    #[arg(long, global = true)]
    pub db: Option<PathBuf>,

    /// Path to a TOML config file (default: ~/.curria/config.toml)
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Choose or show the home library Curria syncs with
    Home {
        #[command(subcommand)]
        action: HomeAction,
    },

    /// Read the home library: its tracks and playlists, and the membership
    /// of every training playlist
    Sync,

    /// List the home library's playlists
    Playlists {
        /// Only training playlists
        #[arg(long)]
        training: bool,

        #[command(subcommand)]
        action: Option<PlaylistsAction>,
    },

    /// Train a label from a home playlist's membership
    TrainOn {
        /// The playlist's path of names, as 'curria playlists' lists it
        playlist: String,

        /// Label name (default: the playlist's name)
        #[arg(long = "as")]
        label: Option<String>,

        /// Add the label's existing examples outside the playlist to it
        #[arg(long, conflicts_with = "withdraw_existing")]
        add_existing: bool,

        /// Withdraw the label's existing examples outside the playlist
        #[arg(long)]
        withdraw_existing: bool,
    },

    /// Stop training a label from its playlist, withdrawing its examples
    TrainOff { label: String },

    /// Ingest audio files and compute their CLAP and MuQ embeddings
    Ingest {
        /// Re-embed all tracks, even those with existing embeddings
        #[arg(long)]
        reprocess: bool,

        /// Number of tracks to process concurrently (default: one per 8 cores,
        /// so 2 on a 10-core machine). One worker needs roughly 1.8 GB of
        /// memory, most of it the MuQ model that all workers share; each
        /// further worker adds roughly 0.4 GB.
        #[arg(long, default_value_t = crate::embedding::encoder::default_ingest_jobs())]
        jobs: usize,
    },

    /// Compute audio features (tempo, key, dynamics, spectral shape) and
    /// each track's intensity over its length
    Analyze {
        /// Recompute features and intensity for all tracks, even those already
        /// at the current versions
        #[arg(long)]
        reprocess: bool,

        /// Number of tracks to analyse concurrently (default: one per core)
        #[arg(long, default_value_t = crate::features::analyze_tracks::default_analyze_jobs())]
        jobs: usize,
    },

    /// Train a multi-label classifier on labeled tracks
    Train {
        /// Number of training epochs
        #[arg(long, default_value_t = crate::modeling::train_model::DEFAULT_EPOCHS)]
        epochs: usize,

        /// Learning rate
        #[arg(long, default_value_t = crate::modeling::train_model::DEFAULT_LEARNING_RATE)]
        lr: f64,

        /// Compute zero-shot baseline before training
        #[arg(long)]
        zero_shot_baseline: bool,

        /// Train on label fits as they stood at this date or time
        /// (e.g. 2026-03-01), rather than as they are now
        #[arg(long)]
        as_of: Option<String>,
    },

    /// Add a label to a track, or rate the label it already has
    Label {
        /// Path of the track, as stored in the library
        track_path: String,

        /// Label name
        label: String,

        /// How well the track fits the label: 5 perfect example, 4 belongs
        /// but not perfect, 3 partly belongs, 2 mostly not, 1 does not belong
        #[arg(long, default_value = "5")]
        fit: u8,
    },

    /// Classify unlabeled tracks using the trained model
    Classify {
        /// Confidence threshold override applied to every label (diagnostic).
        /// When absent, each label uses its own calibrated threshold.
        #[arg(long)]
        threshold: Option<f64>,

        /// Also withdraw unrated suggestions that no longer clear their
        /// threshold under the current model. Rated labels are never touched.
        #[arg(long)]
        all: bool,

        /// Print per-label feature attribution for each classified track
        #[arg(long)]
        explain: bool,

        /// Disable the readiness gate, storing every score as non-provisional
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
        /// What to look for, in your own words
        ///
        /// Put a minus before a word or quoted phrase you don't want, as in
        /// 'flowing and ethereal -vocals -"male voice"'. Tracks that sound
        /// like it rank lower, but may still appear. If it is the name of a
        /// tag, as in '-STILL', the tracks you tagged with it are excluded.
        #[arg(allow_hyphen_values = true)]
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

#[derive(Subcommand)]
pub enum HomeAction {
    /// Choose the home library
    Set {
        /// A Rekordbox 6/7 library (default: the installed one)
        #[arg(long, num_args = 0..=1, value_name = "MASTER_DB", conflicts_with = "playlists")]
        rekordbox: Option<Option<PathBuf>>,

        /// A Traktor collection.nml (default: the newest installed Traktor's)
        #[arg(long, num_args = 0..=1, value_name = "COLLECTION_NML", conflicts_with_all = ["rekordbox", "playlists"])]
        traktor: Option<Option<PathBuf>>,

        /// A music directory with M3U playlists
        #[arg(long, value_name = "MUSIC_DIR")]
        playlists: Option<PathBuf>,

        /// Where the playlists are (default: MUSIC_DIR/Playlists)
        #[arg(long, requires = "playlists")]
        playlist_dir: Option<PathBuf>,
    },

    /// Show the home library and its training playlists
    Show,
}

#[derive(Subcommand)]
pub enum PlaylistsAction {
    /// Write one playlist per label subdirectory of DIR (folder buckets)
    FromFolders { dir: PathBuf },
}

/// Run one parsed command line.
pub fn run(cli: Cli) -> Result<()> {
    let library = Library::open(&Paths::resolve(cli.db, cli.config)?)?;
    for notice in library.migration_notices() {
        eprintln!("{notice}");
    }

    match cli.command {
        Commands::Home {
            action:
                HomeAction::Set {
                    rekordbox,
                    traktor,
                    playlists,
                    playlist_dir,
                },
        } => home::set(
            &library,
            home::Choice {
                rekordbox,
                traktor,
                music_dir: playlists,
                playlist_dir,
            },
        ),
        Commands::Home {
            action: HomeAction::Show,
        } => home::show(&library),
        Commands::Sync => sync::run(&library),
        Commands::Playlists {
            action: Some(PlaylistsAction::FromFolders { dir }),
            ..
        } => playlists::from_folders(&library, &dir),
        Commands::Playlists {
            training,
            action: None,
        } => playlists::list(&library, training),
        Commands::TrainOn {
            playlist,
            label,
            add_existing,
            withdraw_existing,
        } => {
            let existing = match (add_existing, withdraw_existing) {
                (true, _) => Some(ExistingExamples::AddToPlaylist),
                (_, true) => Some(ExistingExamples::Withdraw),
                _ => None,
            };
            playlists::train_on(&library, &playlist, label.as_deref(), existing)
        }
        Commands::TrainOff { label } => playlists::train_off(&library, &label),
        Commands::Ingest { reprocess, jobs } => ingest::run(&library, reprocess, jobs),
        Commands::Analyze { reprocess, jobs } => analyze::run(&library, reprocess, jobs),
        Commands::Train {
            epochs,
            lr,
            zero_shot_baseline,
            as_of,
        } => train::run(&library, epochs, lr, zero_shot_baseline, as_of),
        Commands::Label {
            track_path,
            label,
            fit,
        } => label::run(&library, &track_path, &label, fit),
        Commands::Classify {
            threshold,
            all,
            explain,
            no_gate,
        } => classify::run(&library, threshold, all, explain, no_gate),
        Commands::Readiness { label } => readiness::run(&library, label.as_deref()),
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
            let tempo = tempo.as_deref().map(parse_tempo_range).transpose()?;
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
            search::run(&library, &query, limit, &filters, mode, explain)
        }
        Commands::List { label, sort } => list::run(&library, label.as_deref(), sort.as_deref()),
        Commands::Dedup {
            similarity_threshold,
            confirm,
        } => dedup::run(&library, similarity_threshold, confirm),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn train_settings(args: &[&str]) -> (usize, f64) {
        let cli = Cli::try_parse_from(args).unwrap();
        match cli.command {
            Commands::Train { epochs, lr, .. } => (epochs, lr),
            _ => panic!("expected the train command"),
        }
    }

    #[test]
    fn train_defaults_to_settings_that_fit_the_head() {
        assert_eq!(train_settings(&["curria", "train"]), (500, 0.01));
    }

    #[test]
    fn train_flags_override_the_defaults() {
        let settings = train_settings(&["curria", "train", "--epochs", "100", "--lr", "0.001"]);

        assert_eq!(settings, (100, 0.001));
    }

    #[test]
    fn a_search_query_may_start_with_a_minus() {
        let cases: [&[&str]; 3] = [
            &[
                "curria",
                "search",
                "-vocals flowing",
                "--limit",
                "5",
                "--match-section",
            ],
            &[
                "curria",
                "search",
                "--limit",
                "5",
                "--match-section",
                "-vocals flowing",
            ],
            &[
                "curria",
                "search",
                "--match-section",
                "-vocals flowing",
                "--limit=5",
            ],
        ];
        for args in cases {
            let cli = Cli::try_parse_from(args).unwrap();
            let Commands::Search {
                query,
                limit,
                match_section,
                ..
            } = cli.command
            else {
                panic!("expected the search command");
            };
            assert_eq!(
                (query.as_str(), limit, match_section),
                ("-vocals flowing", 5, true),
                "{args:?}"
            );
        }
    }
}
