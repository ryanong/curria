//! Vet candidate sound terms against a library before they ship.
//!
//! For each term it prints how its CLAP likeness spreads over the library,
//! how many songs a threshold would give it, and the songs most and least
//! like it, so a threshold can be chosen by listening to both ends.
//!
//! ```text
//! cargo run --release --example vet_sound_terms -- <db> [terms.txt]
//! ```
//!
//! `terms.txt` holds one candidate per line. Without it the shipped
//! vocabulary is vetted, each term at its shipped threshold.
//!
//! CLAP reads a phrase as one idea, so "tribal drums" is not "tribal" plus
//! "drums". A plain word like "drums" scores almost every dance song alike: it
//! is flagged here because its likeness barely separates songs, and should be
//! replaced by a more specific phrase or dropped.
//!
//! Nothing is written to the database.

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

use curria::catalog::TrackId;
use curria::embedding::encoder::{ClapTextEncoder, detect_device};
use curria::embedding::vectors::cosine_similarity;
use curria::sound_tags::vocabulary::Vocabulary;
use curria::{Config, Library};

/// A term whose likeness spreads less than this between the 10th and 90th
/// percentile songs barely separates them. On a 1,011-song library, "tabla",
/// "handpan", "rain" and "vocals" fell below it and scored nearly every song
/// alike; specific phrases spread 0.2 to 0.35.
const MIN_SPREAD: f32 = 0.15;

/// Songs listed at each end of a term's likeness.
const SHOWN_SONGS: usize = 5;

struct Candidate {
    text: String,
    threshold: Option<f32>,
}

struct Likeness {
    track_id: TrackId,
    score: f32,
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(db) = args.next() else {
        bail!("usage: vet_sound_terms <db> [terms.txt]");
    };
    let candidates = match args.next() {
        Some(path) => read_candidates(&PathBuf::from(path))?,
        None => shipped_candidates(),
    };

    let library = Library::open_with(&PathBuf::from(db), Config::default())?;
    let means = library.embeddings().all_mean_embeddings()?;
    if means.is_empty() {
        bail!("The library has no embeddings to score against");
    }
    let titles = titles(&library)?;
    let encoder = ClapTextEncoder::new(&detect_device()?)?;

    println!("{} songs\n", means.len());
    for candidate in &candidates {
        let text_embedding = encoder.encode_text(&candidate.text)?;
        let mut likeness: Vec<Likeness> = means
            .iter()
            .map(|(track_id, embedding)| Likeness {
                track_id: *track_id,
                score: cosine_similarity(&text_embedding, embedding),
            })
            .collect();
        likeness.sort_by(|a, b| b.score.total_cmp(&a.score));
        report(candidate, &likeness, &titles);
    }
    Ok(())
}

fn read_candidates(path: &PathBuf) -> Result<Vec<Candidate>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| Candidate {
            text: line.to_string(),
            threshold: None,
        })
        .collect())
}

fn shipped_candidates() -> Vec<Candidate> {
    Vocabulary::shipped()
        .terms()
        .iter()
        .map(|term| Candidate {
            text: term.text.clone(),
            threshold: Some(term.threshold),
        })
        .collect()
}

fn titles(library: &Library) -> Result<HashMap<TrackId, String>> {
    Ok(library
        .catalog()
        .tracks()?
        .into_iter()
        .map(|track| (track.id(), track.display_title().to_string()))
        .collect())
}

/// `likeness` is sorted most alike first.
fn report(candidate: &Candidate, likeness: &[Likeness], titles: &HashMap<TrackId, String>) {
    let spread = percentile(likeness, 0.1) - percentile(likeness, 0.9);
    let flag = if spread < MIN_SPREAD {
        "  ⚠ barely separates songs: use a more specific phrase or drop it"
    } else {
        ""
    };
    println!("── {} ──{flag}", candidate.text);
    println!(
        "  likeness: top {:.3} · p90 {:.3} · median {:.3} · p10 {:.3} · bottom {:.3} · spread {spread:.3}",
        likeness[0].score,
        percentile(likeness, 0.1),
        percentile(likeness, 0.5),
        percentile(likeness, 0.9),
        likeness[likeness.len() - 1].score,
    );
    if let Some(threshold) = candidate.threshold {
        let count = likeness.iter().filter(|l| l.score >= threshold).count();
        println!("  {count} songs at or above {threshold:.3}");
    }
    println!("  most alike:");
    for entry in likeness.iter().take(SHOWN_SONGS) {
        print_song(entry, titles);
    }
    println!("  least alike:");
    for entry in likeness.iter().rev().take(SHOWN_SONGS) {
        print_song(entry, titles);
    }
    println!();
}

/// The score `fraction` of the way down the list, most alike first.
fn percentile(likeness: &[Likeness], fraction: f32) -> f32 {
    let index = ((likeness.len() - 1) as f32 * fraction).round() as usize;
    likeness[index].score
}

fn print_song(entry: &Likeness, titles: &HashMap<TrackId, String>) {
    let title = titles.get(&entry.track_id).map_or("?", String::as_str);
    println!("    {:.3}  {title}", entry.score);
}
