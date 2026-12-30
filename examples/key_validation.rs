//! The key sanity check (task 5.7).
//!
//! Compares the computed key against the `initialkey` tag on the 959 tracks
//! that carry one. This is **not** a gate, and deliberately so: unlike the
//! Traktor beatgrids the tempo estimator is scored against, these tags carry no
//! confidence, no provenance and no evidence that anybody checked them. Several
//! hundred of them were almost certainly written by the same class of automatic
//! estimator being tested here, so agreement is a sanity check on the
//! implementation rather than a measurement of correctness.
//!
//! What it can show is the shape of the disagreement. A key estimator that is
//! broken disagrees at chance (1 in 24). One that is working but hears a
//! different tonal centre disagrees in structured ways — relative major/minor
//! and neighbouring fifths — because those keys share most of their pitch
//! content. The split between those two outcomes is the whole point of the
//! report.
//!
//! ```text
//! cargo run --release --example key_validation -- <db>
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use curria::Library;
use curria::catalog::{Track, TrackId};
use curria::features::AudioFeatures;
use curria::features::MusicalKey;
use curria::features::audio_features::{KEY_THRESHOLD, key_name};

/// Chance rates for the three agreement classes, over 24 keys.
///
/// Printed next to every figure, because "38% exact" means nothing until it is
/// read against the 4.2% a coin would score.
const CHANCE_EXACT: f64 = 1.0 / 24.0;
const CHANCE_RELATIVE: f64 = 1.0 / 24.0;
/// Four neighbours: a fifth up and down, in each mode's own wheel position.
const CHANCE_FIFTH: f64 = 4.0 / 24.0;

fn main() -> anyhow::Result<()> {
    let db = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or(curria::infra::paths::default_db_path()?);
    let library = Library::open_with(&db, Default::default())?;

    let tracks: HashMap<TrackId, Track> = library
        .catalog()
        .tracks()?
        .into_iter()
        .map(|t| (t.id(), t))
        .collect();
    let features: HashMap<TrackId, AudioFeatures> = library
        .features()
        .all()?
        .into_iter()
        .map(|(id, _version, f)| (id, f))
        .collect();
    let labels = label_map(&library, &tracks)?;

    // The comparison set: a parseable key tag and a computed feature row.
    let mut pairs: Vec<Pair> = Vec::new();
    let mut unparseable = 0usize;
    for (id, track) in &tracks {
        let Some(raw) = track
            .tags
            .key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
        else {
            continue;
        };
        let Some(f) = features.get(id) else { continue };
        let Some(tag) = parse_key(raw) else {
            unparseable += 1;
            continue;
        };
        pairs.push(Pair {
            track_id: *id,
            tag,
            ours: f.overall_key(),
            confidence: f.key_confidence,
        });
    }

    println!("# Key sanity check against the `initialkey` tags\n");
    println!("## Comparison set\n");
    println!(
        "  {} tracks carry a key tag and a computed feature row{}.",
        pairs.len(),
        if unparseable > 0 {
            format!(", {unparseable} further tags could not be parsed")
        } else {
            String::new()
        }
    );
    println!(
        "  Formats: {}",
        histogram(pairs.iter().map(|p| {
            Path::new(&tracks[&p.track_id].path())
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("none")
                .to_lowercase()
        }))
    );
    println!(
        "  Labels: {}",
        histogram(pairs.iter().map(|p| {
            labels
                .get(&p.track_id)
                .cloned()
                .unwrap_or_else(|| "-".into())
        }))
    );

    println!("\n## Agreement\n");
    println!(
        "  {:<24} {:>5} {:>8} {:>8} {:>9} {:>8} {:>10}",
        "set", "n", "abstain", "exact", "relative", "fifth", "any of the 3"
    );
    let all = Score::of(&pairs, |_| true);
    all.print("all tagged tracks");
    let confident = Score::of(&pairs, |p| p.confidence >= KEY_THRESHOLD);
    confident.print(&format!("key_confidence >= {KEY_THRESHOLD:.2}"));

    println!(
        "\n  Chance, over 24 keys: exact {:.1}%, relative {:.1}%, fifth {:.1}%, \
         any {:.1}%.",
        CHANCE_EXACT * 100.0,
        CHANCE_RELATIVE * 100.0,
        CHANCE_FIFTH * 100.0,
        (CHANCE_EXACT + CHANCE_RELATIVE + CHANCE_FIFTH) * 100.0
    );

    println!("\n## By confidence band\n");
    println!(
        "  {:<24} {:>5} {:>8} {:>8} {:>9} {:>8} {:>10}",
        "band", "n", "abstain", "exact", "relative", "fifth", "any of the 3"
    );
    for (low, high) in [(0.0, 0.3), (0.3, 0.5), (0.5, 0.7), (0.7, 1.01)] {
        let band = Score::of(&pairs, |p| p.confidence >= low && p.confidence < high);
        if band.answered == 0 && band.total == 0 {
            continue;
        }
        band.print(&format!("{low:.2} – {high:.2}"));
    }
    println!(
        "\n  A working estimator's agreement rises with its own confidence. A flat\n  \
         profile would say the confidence means nothing, which is the failure this\n  \
         band table is here to catch."
    );

    println!("\n## Mode\n");
    let mode_pairs: Vec<&Pair> = pairs.iter().filter(|p| p.ours.is_some()).collect();
    let mode_agree = mode_pairs
        .iter()
        .filter(|p| p.ours.unwrap().1 == p.tag.1)
        .count();
    let tag_minor = pairs.iter().filter(|p| !p.tag.1).count();
    let ours_minor = mode_pairs.iter().filter(|p| !p.ours.unwrap().1).count();
    println!(
        "  Mode agreement {:.1}% over {} answered tracks.",
        100.0 * mode_agree as f64 / mode_pairs.len().max(1) as f64,
        mode_pairs.len()
    );
    println!(
        "  Minor share: tags {:.1}%, ours {:.1}%.",
        100.0 * tag_minor as f64 / pairs.len().max(1) as f64,
        100.0 * ours_minor as f64 / mode_pairs.len().max(1) as f64
    );
    println!(
        "  Major and minor share a pitch collection, so a profile match that gets the\n  \
         tonic right and the mode wrong is the expected near-miss, not a defect."
    );

    println!("\n## Where the disagreements sit\n");
    let mut intervals: HashMap<i32, usize> = HashMap::new();
    for p in &pairs {
        let Some((tonic, _)) = p.ours else { continue };
        let semitones = ((tonic as i32 - p.tag.0 as i32) + 12) % 12;
        *intervals.entry(semitones).or_default() += 1;
    }
    let answered = intervals.values().sum::<usize>().max(1);
    let mut rows: Vec<(i32, usize)> = intervals.into_iter().collect();
    rows.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    println!("  {:<28} {:>6} {:>8}", "interval ours − tag", "n", "share");
    for (semitones, n) in rows.iter().take(6) {
        println!(
            "  {:<28} {:>6} {:>7.1}%",
            interval_name(*semitones),
            n,
            100.0 * *n as f64 / answered as f64
        );
    }

    println!("\n## Sample of the exact disagreements\n");
    let mut disagreements: Vec<(f32, String, String, String)> = pairs
        .iter()
        .filter_map(|p| {
            let (tonic, major) = p.ours?;
            if (tonic, major) == p.tag {
                return None;
            }
            Some((
                p.confidence,
                key_name(p.tag.0, p.tag.1),
                format!(
                    "{} ({})",
                    key_name(tonic, major),
                    MusicalKey::new(tonic, major).camelot()
                ),
                file_name(tracks[&p.track_id].path()),
            ))
        })
        .collect();
    disagreements.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    println!("  {:>5} {:>8} {:>14}  track", "conf", "tag", "ours");
    for (confidence, tag, ours, name) in disagreements.iter().take(12) {
        println!("  {confidence:>5.2} {tag:>8} {ours:>14}  {name}");
    }

    println!("\n## How to read this\n");
    println!(
        "  The tags are not ground truth. They have no confidence attached, no record\n  \
         of who or what wrote them, and nothing in this library ever validated them —\n  \
         which is why task 5.7 calls this a secondary sanity check and why no gate\n  \
         hangs on it. Agreement far above chance says the two estimators hear the same\n  \
         music; agreement at chance would say ours is broken. Neither says the tags\n  \
         are right."
    );

    Ok(())
}

/// One track's computed key set against its tag.
struct Pair {
    track_id: TrackId,
    /// Tonic pitch class and `true` for major, from the tag.
    tag: (u8, bool),
    /// The same from the estimator, `None` where it found no key at all.
    ours: Option<(u8, bool)>,
    confidence: f32,
}

/// Agreement counts for one subset.
#[derive(Default)]
struct Score {
    total: usize,
    answered: usize,
    exact: usize,
    relative: usize,
    fifth: usize,
}

impl Score {
    fn of(pairs: &[Pair], include: impl Fn(&Pair) -> bool) -> Self {
        let mut score = Score::default();
        for p in pairs.iter().filter(|p| include(p)) {
            score.total += 1;
            let Some(ours) = p.ours else { continue };
            score.answered += 1;
            if ours == p.tag {
                score.exact += 1;
            } else if is_relative(ours, p.tag) {
                score.relative += 1;
            } else if is_fifth_neighbour(ours, p.tag) {
                score.fifth += 1;
            }
        }
        score
    }

    fn print(&self, name: &str) {
        let pct = |n: usize| {
            if self.answered == 0 {
                "      -".to_string()
            } else {
                format!("{:6.1}%", 100.0 * n as f64 / self.answered as f64)
            }
        };
        let abstained = self.total - self.answered;
        println!(
            "  {:<24} {:>5} {:>7.1}% {:>8} {:>9} {:>8} {:>10}",
            name,
            self.total,
            if self.total == 0 {
                0.0
            } else {
                100.0 * abstained as f64 / self.total as f64
            },
            pct(self.exact),
            pct(self.relative),
            pct(self.fifth),
            pct(self.exact + self.relative + self.fifth),
        );
    }
}

/// Whether two keys are relative major and minor of each other — the same seven
/// notes, differing only in which one is heard as home.
fn is_relative(a: (u8, bool), b: (u8, bool)) -> bool {
    if a.1 == b.1 {
        return false;
    }
    let (major, minor) = if a.1 { (a.0, b.0) } else { (b.0, a.0) };
    (major + 9) % 12 == minor
}

/// Whether two keys are a fifth apart in the same mode: adjacent on the Camelot
/// wheel, six of seven notes shared.
fn is_fifth_neighbour(a: (u8, bool), b: (u8, bool)) -> bool {
    a.1 == b.1 && ((a.0 + 7) % 12 == b.0 || (b.0 + 7) % 12 == a.0)
}

/// Parse a tag key such as `Dm`, `F#`, `Bbm`, `Amin` or `8A`.
///
/// Returns `None` rather than guessing when the string is not a key: an
/// unparseable tag is excluded from the comparison, never scored as a miss.
fn parse_key(raw: &str) -> Option<(u8, bool)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Camelot / Open Key notation, e.g. `8A`, `12B`.
    if let Some(key) = parse_camelot(trimmed) {
        return Some(key);
    }

    let lower = trimmed.to_lowercase();
    let minor = lower.ends_with('m') || lower.contains("min");
    let mut chars = trimmed.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let base = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let accidental = match chars.next() {
        Some('#') => 1,
        Some('b') => -1,
        _ => 0,
    };
    let tonic = ((base + accidental) + 12) % 12;
    Some((tonic as u8, !minor))
}

/// Camelot notation, inverted from [`MusicalKey::camelot`] by lookup rather than by a
/// second derivation, so the two can never drift apart.
fn parse_camelot(raw: &str) -> Option<(u8, bool)> {
    let upper = raw.to_uppercase();
    if !upper.ends_with('A') && !upper.ends_with('B') {
        return None;
    }
    if !upper[..upper.len() - 1].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    (0..12u8)
        .flat_map(|tonic| [(tonic, true), (tonic, false)])
        .find(|&(tonic, major)| MusicalKey::new(tonic, major).camelot() == upper)
}

fn interval_name(semitones: i32) -> String {
    const NAMES: [&str; 12] = [
        "unison (same tonic)",
        "minor 2nd",
        "major 2nd",
        "minor 3rd",
        "major 3rd",
        "perfect 4th",
        "tritone",
        "perfect 5th",
        "minor 6th",
        "major 6th (relative)",
        "minor 7th",
        "major 7th",
    ];
    format!("{:<2} {}", semitones, NAMES[semitones as usize % 12])
}

fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

fn histogram(values: impl Iterator<Item = String>) -> String {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for v in values {
        *counts.entry(v).or_default() += 1;
    }
    let mut rows: Vec<(String, usize)> = counts.into_iter().collect();
    rows.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    rows.iter()
        .map(|(name, n)| format!("{name} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Manual label per track, for the composition summary.
fn label_map(
    library: &Library,
    tracks: &HashMap<TrackId, Track>,
) -> anyhow::Result<HashMap<TrackId, String>> {
    let mut map = HashMap::new();
    for id in tracks.keys() {
        if let Some(label) = library
            .labels()
            .labels_for(*id)?
            .into_iter()
            .find(|l| l.is_positive())
        {
            map.insert(*id, label.name);
        }
    }
    Ok(map)
}
