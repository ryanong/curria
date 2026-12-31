//! See how phrases do as sound tags on a library, to choose suggestions.
//!
//! For each term it prints how its likeness spreads over the library,
//! how many songs a threshold would give it, and the songs most and least
//! like it, so a line can be chosen by listening to both sides of it.
//!
//! ```text
//! cargo run --release --example vet_sound_terms -- <db> [terms.txt]
//! ```
//!
//! `terms.txt` holds one candidate per line. A line such as `piano = 94` asks
//! for the threshold that gives the term 94 songs, and lists the songs on both
//! sides of it. Without the file the shipped suggestions are vetted, each
//! at its shipped line.
//!
//! The listening model reads a phrase as one idea, so "tribal drums" is not "tribal" plus
//! "drums". A plain word like "drums" scores almost every dance song alike: it
//! is flagged here because its likeness barely separates songs, and should be
//! replaced by a more specific phrase or dropped.
//!
//! Nothing is written to the database.

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

use curria::catalog::TrackId;
use curria::embedding::text_encoder::TextEncoder;
use curria::embedding::vectors::cosine_similarity;
use curria::sound_tags::find_sound::songs_above_first_line;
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
    cut: Option<Cut>,
}

/// Where a term's songs end.
enum Cut {
    Threshold(f32),
    Songs(usize),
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
    let encoder = TextEncoder::load()?;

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
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(read_candidate)
        .collect()
}

fn read_candidate(line: &str) -> Result<Candidate> {
    let Some((text, songs)) = line.split_once('=') else {
        return Ok(Candidate {
            text: line.to_string(),
            cut: None,
        });
    };
    let songs = songs
        .trim()
        .parse()
        .with_context(|| format!("not a number of songs: {line}"))?;
    Ok(Candidate {
        text: text.trim().to_string(),
        cut: Some(Cut::Songs(songs)),
    })
}

fn shipped_candidates() -> Vec<Candidate> {
    Vocabulary::shipped()
        .terms()
        .iter()
        .map(|term| Candidate {
            text: term.text.clone(),
            cut: Some(Cut::Threshold(term.threshold)),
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

impl Cut {
    /// `likeness` is sorted most alike first. Rounded to two decimals, so the
    /// number of songs is close to the one asked for.
    fn threshold(&self, likeness: &[Likeness]) -> f32 {
        match self {
            Cut::Threshold(threshold) => *threshold,
            Cut::Songs(songs) => {
                let last = (*songs).clamp(1, likeness.len()) - 1;
                (likeness[last].score * 100.0).round() / 100.0
            }
        }
    }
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
    if let Some(cut) = &candidate.cut {
        let threshold = cut.threshold(likeness);
        let count = likeness.iter().filter(|l| l.score >= threshold).count();
        println!("  {count} songs at or above {threshold:.2}");
        let (above, below) = likeness.split_at(count);
        println!("  just above:");
        for entry in &above[count.saturating_sub(SHOWN_SONGS)..] {
            print_song(entry, titles);
        }
        println!("  just below:");
        for entry in below.iter().take(SHOWN_SONGS) {
            print_song(entry, titles);
        }
    }
    print_start(likeness, titles);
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

/// Where the line would start for this phrase if a user typed it.
fn print_start(likeness: &[Likeness], titles: &HashMap<TrackId, String>) {
    let scores: Vec<f32> = likeness.iter().map(|entry| entry.score).collect();
    let above = songs_above_first_line(&scores);
    println!("  if typed, starts with {above} songs, the last:");
    print_song(&likeness[above - 1], titles);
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
