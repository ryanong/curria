//! Cross-check computed loudness against the `iTunNORM` tag (task 6.7).
//!
//! `iTunNORM` is iTunes' Sound Check measurement, written at import time by a
//! completely independent implementation. It is **not** a feature and is never
//! read by the analysis pass — the point of this example is exactly that: an
//! outside measurement of the same quantity, useful precisely because nothing
//! in the pipeline has ever seen it.
//!
//! The first `iTunNORM` field is a volume adjustment in units where 1000 means
//! "no change", so the gain iTunes would apply is `-10·log10(v/1000)` dB, and
//! the loudness it measured is that gain subtracted from Sound Check's target.
//! The target is a constant, so it shifts every estimate equally and cannot
//! affect the correlation — only the offset, which is reported rather than
//! tuned away.
//!
//! What is being validated is the *implementation*, not the standard: a strong
//! correlation means our BS.1770 measurement orders tracks by loudness the way
//! an independent measurement does. A weak one would mean the K-weighting,
//! gating or block handling is wrong.
//!
//! ```text
//! cargo run --release --example loudness_itunnorm -- <db>
//! ```

use std::path::{Path, PathBuf};

use curria::Library;
use lofty::config::ParseOptions;
use lofty::file::AudioFile;
use lofty::mp4::{AtomData, AtomIdent, Ilst, Mp4File};

/// Sound Check's reference level, in dBFS. Only the offset depends on it.
const SOUND_CHECK_TARGET_DB: f64 = -16.5;

fn main() -> anyhow::Result<()> {
    let db = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or(curria::infra::paths::default_db_path()?);
    let library = Library::open_with(&db, Default::default())?;

    let mut pairs: Vec<(String, f64, f64)> = Vec::new();
    let mut without_tag = 0usize;

    for (track_id, _version, features) in library.features().all()? {
        let Some(track) = library.catalog().track(track_id)? else {
            continue;
        };
        match itunnorm_loudness(Path::new(track.path())) {
            Some(reference) => pairs.push((track.source.path, features.lufs as f64, reference)),
            None => without_tag += 1,
        }
    }

    if pairs.is_empty() {
        println!("No iTunNORM tags found in {} tracks.", without_tag);
        return Ok(());
    }

    let ours: Vec<f64> = pairs.iter().map(|p| p.1).collect();
    let theirs: Vec<f64> = pairs.iter().map(|p| p.2).collect();
    let r = pearson(&ours, &theirs);
    let mut deltas: Vec<f64> = pairs.iter().map(|p| p.1 - p.2).collect();
    deltas.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = deltas[deltas.len() / 2];
    let spread = {
        // Median absolute deviation: robust to the handful of files whose tag
        // was written from a different source than the audio now on disk.
        let mut abs: Vec<f64> = deltas.iter().map(|d| (d - median).abs()).collect();
        abs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        abs[abs.len() / 2]
    };

    println!(
        "iTunNORM cross-check: {} tracks carry the tag, {} do not\n\
         Pearson r (our LUFS vs Sound Check's measurement): {:.3}\n\
         Median offset: {:+.2} dB (median absolute deviation {:.2} dB)\n\
         Our LUFS spans {:.1} to {:.1}; the reference spans {:.1} to {:.1}",
        pairs.len(),
        without_tag,
        r,
        median,
        spread,
        ours.iter().cloned().fold(f64::INFINITY, f64::min),
        ours.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        theirs.iter().cloned().fold(f64::INFINITY, f64::min),
        theirs.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
    );

    // The worst disagreements, which are where an implementation bug would
    // show itself rather than in the aggregate.
    let mut worst: Vec<&(String, f64, f64)> = pairs.iter().collect();
    worst.sort_by(|a, b| {
        ((b.1 - b.2) - median)
            .abs()
            .partial_cmp(&((a.1 - a.2) - median).abs())
            .unwrap()
    });
    println!("\nLargest disagreements:");
    for (path, ours, theirs) in worst.iter().take(5) {
        println!(
            "  ours {:>7.1} LUFS, reference {:>7.1} dB, delta {:+6.1}  {}",
            ours,
            theirs,
            ours - theirs,
            path.rsplit('/').next().unwrap_or(path)
        );
    }

    Ok(())
}

/// Loudness implied by an MP4 file's `iTunNORM` atom, in dBFS, if it carries
/// one.
fn itunnorm_loudness(path: &Path) -> Option<f64> {
    let mut file = std::fs::File::open(path).ok()?;
    let mp4 = Mp4File::read_from(&mut file, ParseOptions::new()).ok()?;
    let raw = itunnorm(mp4.ilst()?)?;

    // " 00000A2B 00000A2B ..." — nine hex fields, the first two of which are
    // the left and right volume adjustments.
    let first = raw.split_whitespace().next()?;
    let value = u32::from_str_radix(first, 16).ok()? as f64;
    if value <= 0.0 {
        return None;
    }
    let gain_db = -10.0 * (value / 1000.0).log10();
    Some(SOUND_CHECK_TARGET_DB - gain_db)
}

fn itunnorm(atoms: &Ilst) -> Option<&str> {
    let atom = atoms.into_iter().find(|atom| {
        matches!(atom.ident(), AtomIdent::Freeform { name, .. } if name.eq_ignore_ascii_case("iTunNORM"))
    })?;
    atom.data().find_map(|data| match data {
        AtomData::UTF8(text) | AtomData::UTF16(text) => Some(text.as_str()),
        _ => None,
    })
}

fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let mean_a = a.iter().sum::<f64>() / n;
    let mean_b = b.iter().sum::<f64>() / n;
    let mut cov = 0.0;
    let mut var_a = 0.0;
    let mut var_b = 0.0;
    for (x, y) in a.iter().zip(b) {
        let dx = x - mean_a;
        let dy = y - mean_b;
        cov += dx * dy;
        var_a += dx * dx;
        var_b += dy * dy;
    }
    if var_a <= 0.0 || var_b <= 0.0 {
        return f64::NAN;
    }
    cov / (var_a.sqrt() * var_b.sqrt())
}
