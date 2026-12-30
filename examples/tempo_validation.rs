//! The tempo validation gate (task group 4).
//!
//! Scores the computed tempo estimator against the reference tempos this
//! library retains: the 186 integer BPM tags imported from other software, and
//! the Traktor beatgrids carried in `id3v2_priv.TRAKTOR4` frames. The gate and
//! its tolerance are fixed in D14 of the change's `design.md`, written before
//! this was ever run — the thresholds are read from the constants below and
//! must match that document.
//!
//! ```text
//! cargo run --release --example tempo_validation -- <db>
//! ```
//!
//! The reference table is populated on first run from the tags and the Traktor
//! frames, so the comparison is reproducible from the database alone.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use curria::Library;
use curria::catalog::{Track, TrackId};
use curria::lab::repository::{LabRepository, TempoReference};
use curria::lab::traktor;

/// Relative tolerance for calling an estimate and a reference the same tempo
/// (D14). Wide enough to absorb the ±0.5 BPM rounding in tag values.
const TOLERANCE: f64 = 0.02;

/// Metrical ratios an octave-corrected match may apply (D14).
const RATIOS: [f64; 5] = [1.0, 2.0, 0.5, 3.0, 1.0 / 3.0];

/// Gate: octave-corrected agreement against the Traktor beatgrids.
const MIN_OCTAVE_CORRECTED: f64 = 0.80;

/// Gate: share of the reference set the estimator may decline to answer.
const MAX_ABSTENTION: f64 = 0.15;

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

    let reference = ensure_reference(&library, &tracks)?;
    if reference.is_empty() {
        println!("No reference tempos available; nothing to validate against.");
        return Ok(());
    }

    let features: HashMap<TrackId, curria::features::AudioFeatures> = library
        .features()
        .all()?
        .into_iter()
        .map(|(id, _version, f)| (id, f))
        .collect();

    let labels = label_map(&library, &tracks)?;

    println!("# Tempo validation report\n");
    describe_skew(&reference, &tracks, &labels);

    let tag = score(&reference, &features, |r| r.tag_bpm);
    let traktor_score = score(&reference, &features, |r| r.traktor_bpm);

    println!("\n## Agreement\n");
    println!(
        "{:<22} {:>5} {:>7} {:>9} {:>9} {:>7} {:>8}",
        "reference", "n", "abstain", "raw", "oct-corr", "oct-err", "any-cand"
    );
    tag.print("tag BPM (rounded)");
    traktor_score.print("Traktor beatgrid");

    println!("\n## Per-label breakdown (Traktor beatgrid)\n");
    println!(
        "{:<22} {:>5} {:>7} {:>9} {:>9} {:>7} {:>8}",
        "label", "n", "abstain", "raw", "oct-corr", "oct-err", "any-cand"
    );
    let mut label_names: Vec<&String> = labels.values().collect::<Vec<_>>();
    label_names.sort();
    label_names.dedup();
    let label_names: Vec<String> = label_names.into_iter().cloned().collect();
    for label in &label_names {
        let subset: Vec<TempoReference> = reference
            .iter()
            .filter(|r| labels.get(&r.track_id) == Some(label))
            .cloned()
            .collect();
        if subset.is_empty() {
            continue;
        }
        score(&subset, &features, |r| r.traktor_bpm).print(label);
    }

    println!("\n## Gate (D14, fixed before this was run)\n");
    let agreement_ok = traktor_score.octave_corrected_rate() >= MIN_OCTAVE_CORRECTED;
    let abstention_ok = traktor_score.abstention_rate() <= MAX_ABSTENTION;
    println!(
        "  octave-corrected agreement {:.1}% (threshold {:.0}%): {}",
        traktor_score.octave_corrected_rate() * 100.0,
        MIN_OCTAVE_CORRECTED * 100.0,
        if agreement_ok { "PASS" } else { "FAIL" }
    );
    println!(
        "  abstention {:.1}% (limit {:.0}%): {}",
        traktor_score.abstention_rate() * 100.0,
        MAX_ABSTENTION * 100.0,
        if abstention_ok { "PASS" } else { "FAIL" }
    );
    println!(
        "\n  GATE: {}",
        if agreement_ok && abstention_ok {
            "PASS — tempo may enter the classifier (task group 8)"
        } else {
            "FAIL — per task 4.8, tempo stays a search and display feature only"
        }
    );

    report_measured_tempos(&library, &features, &tracks)?;
    report_abstentions(&reference, &features, &tracks, &labels);
    report_still_pulselessness(&features, &labels);
    report_hard_cases(&features, &tracks, &labels);

    println!("\n## Worst disagreements (Traktor beatgrid, octave-corrected)\n");
    let mut misses: Vec<(f64, &TempoReference, f64)> = Vec::new();
    for r in &reference {
        let (Some(ref_bpm), Some(est)) = (
            r.traktor_bpm,
            features.get(&r.track_id).and_then(pulsed_tempo),
        ) else {
            continue;
        };
        let error = RATIOS
            .iter()
            .map(|ratio| ((est * ratio - ref_bpm) / ref_bpm).abs())
            .fold(f64::INFINITY, f64::min);
        if error > TOLERANCE {
            misses.push((error, r, est));
        }
    }
    misses.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    for (error, r, est) in misses.iter().take(10) {
        let name = tracks
            .get(&r.track_id)
            .map(|t| t.path().rsplit('/').next().unwrap_or(t.path()).to_string())
            .unwrap_or_default();
        println!(
            "  ours {:>7.1}, Traktor {:>7.2}, off by {:>5.1}%  {}",
            est,
            r.traktor_bpm.unwrap_or_default(),
            error * 100.0,
            name
        );
    }

    println!("\n## How to read this\n");
    println!(
        "  The reference set is not a sample of the library. It is 100% mp3 —\n\
         every m4a file in the library is absent — and it is weighted toward\n\
         grid-locked club material, which is the case a tempogram handles best.\n\
         Strong agreement here is therefore necessary but not sufficient: it\n\
         says nothing about drone, Konnakol, taiko or free-time material, for\n\
         which no ground truth exists at all. Weak agreement would nonetheless\n\
         be disqualifying."
    );

    Ok(())
}

/// How near a measured tempo must be to a known one to count as right.
fn is_right(measured: f64, known: f64) -> bool {
    let gap = (measured - known).abs();
    gap <= 2.0 || gap <= 0.03 * known
}

/// Measure every tempo as the app does, and compare it with the tempo the user
/// set or the BPM in the file, by how strong the beat is. A song never votes on
/// its own tempo, so its known one is held out.
fn report_measured_tempos(
    library: &Library,
    features: &HashMap<TrackId, curria::features::AudioFeatures>,
    tracks: &HashMap<TrackId, Track>,
) -> anyhow::Result<()> {
    const BANDS: [(f32, f32); 4] = [(0.0, 0.10), (0.10, 0.30), (0.30, 0.40), (0.40, 1.01)];

    let check = library.measure_tempo().run()?;
    let measured = library.tempos().all()?;
    let known: Vec<(TrackId, f64)> = library
        .tempos()
        .voters()?
        .into_iter()
        .map(|voter| (voter.track_id, voter.bpm))
        .collect();

    println!("\n## Measured tempos against known ones (within 2 BPM or 3%)\n");
    println!(
        "  {:<14} {:>5} {:>6} {:>7}",
        "confidence", "songs", "right", "share"
    );
    for (from, to) in BANDS {
        let answers: Vec<bool> = known
            .iter()
            .filter(|(id, _)| {
                features
                    .get(id)
                    .is_some_and(|f| (from..to).contains(&f.beat_confidence))
            })
            .filter_map(|(id, bpm)| Some(is_right(measured.get(id)?.bpm?, *bpm)))
            .collect();
        let right = answers.iter().filter(|right| **right).count();
        println!(
            "  {:<14} {:>5} {:>6} {:>6.1}%",
            format!("{from:.2}-{:.2}", to.min(1.0)),
            answers.len(),
            right,
            100.0 * right as f64 / answers.len().max(1) as f64
        );
    }
    println!(
        "\n  Sure tempos against file BPMs: {} of {} agree; writing is {}",
        check.agreeing,
        check.songs,
        if check.allows_writing() {
            "offered"
        } else {
            "not offered"
        }
    );

    println!("\n  Wrong between 0.10 and 0.30:");
    for (id, bpm) in &known {
        let (Some(tempo), Some(f)) = (measured.get(id).and_then(|m| m.bpm), features.get(id))
        else {
            continue;
        };
        if (0.10..0.30).contains(&f.beat_confidence) && !is_right(tempo, *bpm) {
            println!(
                "    {:.2}  measured {tempo:.0}, known {bpm:.0}  {}",
                f.beat_confidence,
                tracks[id].display_title()
            );
        }
    }
    Ok(())
}

/// Break down the abstentions, because the gate's second condition turns on
/// them: the reference set is gridded material, so every abstention in it is a
/// tempo the estimator was asked for and did not give.
///
/// What this cannot show is whether the tempogram had the right answer before
/// `PULSE_THRESHOLD` discarded it. Below the threshold the candidate list is
/// emptied on purpose (task 3.7 — no low-confidence guesses left lying around),
/// so the record of an abstaining track holds no tempo to check. The sweep that
/// follows is therefore the closest available reading of what a lower threshold
/// would buy and what it would cost.
fn report_abstentions(
    reference: &[TempoReference],
    features: &HashMap<TrackId, curria::features::AudioFeatures>,
    tracks: &HashMap<TrackId, Track>,
    labels: &HashMap<TrackId, String>,
) {
    use curria::features::audio_features::PULSE_THRESHOLD;

    let mut rows: Vec<(f64, String, String, f64)> = Vec::new();
    for r in reference {
        let (Some(ref_bpm), Some(f)) = (r.traktor_bpm, features.get(&r.track_id)) else {
            continue;
        };
        if pulsed_tempo(f).is_some() {
            continue;
        }
        let name = tracks
            .get(&r.track_id)
            .map(|t| t.path().rsplit('/').next().unwrap_or(t.path()).to_string())
            .unwrap_or_default();
        rows.push((
            f.beat_confidence as f64,
            labels
                .get(&r.track_id)
                .cloned()
                .unwrap_or_else(|| "-".into()),
            name,
            ref_bpm,
        ));
    }
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());

    println!("\n## Abstentions (Traktor beatgrid)\n");
    if rows.is_empty() {
        println!("  None.");
        return;
    }
    let by_label = |want: &str| rows.iter().filter(|r| r.1 == want).count();
    println!(
        "  {} abstentions: FLOWING {}, STILL {}, STACATO {}, LYRICAL {}.",
        rows.len(),
        by_label("FLOWING"),
        by_label("STILL"),
        by_label("STACATO"),
        by_label("LYRICAL")
    );
    println!(
        "  Candidate lists are empty by construction below the {:.2} threshold, so\n  \
         none of these can be checked for a withheld-but-correct tempo.",
        PULSE_THRESHOLD
    );
    println!("\n  {:<8} {:>5} {:>8}  track", "label", "conf", "Traktor");
    for (conf, label, name, ref_bpm) in &rows {
        println!("  {:<8} {:>5.3} {:>8.1}  {}", label, conf, ref_bpm, name);
    }

    // What lowering the threshold would do. The gate is not re-run at these
    // values — agreement cannot be recomputed without re-analysing — so this
    // reports only the two quantities the stored confidences do settle: how
    // many gridded tracks would get an answer, and how much of the pulseless
    // set would be given a pulse.
    println!("\n  Threshold sweep (agreement not recomputed; see note below)\n");
    println!(
        "  {:>9} {:>11} {:>16}",
        "threshold", "abstention", "STILL pulsed"
    );
    let gridded: Vec<f64> = reference
        .iter()
        .filter(|r| r.traktor_bpm.is_some())
        .filter_map(|r| features.get(&r.track_id))
        .map(|f| f.beat_confidence as f64)
        .collect();
    let still: Vec<f64> = features
        .iter()
        .filter(|(id, _)| labels.get(id).map(String::as_str) == Some("STILL"))
        .map(|(_, f)| f.beat_confidence as f64)
        .collect();
    for threshold in [0.10, 0.15, 0.20, 0.25, PULSE_THRESHOLD as f64] {
        let abstain = gridded.iter().filter(|c| **c < threshold).count();
        let pulsed = still.iter().filter(|c| **c >= threshold).count();
        println!(
            "  {:>9.2} {:>6} {:>4.1}% {:>8} {:>5.1}%{}",
            threshold,
            abstain,
            100.0 * abstain as f64 / gridded.len() as f64,
            pulsed,
            100.0 * pulsed as f64 / still.len() as f64,
            if (threshold - PULSE_THRESHOLD as f64).abs() < 1e-9 {
                "   <- shipped"
            } else {
                ""
            }
        );
    }
    println!(
        "\n  Reading the sweep: a lower threshold gives more of the STILL folder a\n  \
         tempo. Those are shown as estimates, and the comparison with known\n  \
         tempos above says how often they are right."
    );
}

/// Task 4.7: the STILL folder is the library's proxy pulseless set, so
/// `beat_confidence` there is the one place a fabricated pulse would show up
/// most plainly. Reported over the whole library rather than the reference
/// subset, since only 15 STILL tracks carry a beatgrid.
fn report_still_pulselessness(
    features: &HashMap<TrackId, curria::features::AudioFeatures>,
    labels: &HashMap<TrackId, String>,
) {
    let mut by_label: HashMap<&str, Vec<&curria::features::AudioFeatures>> = HashMap::new();
    for (id, f) in features {
        if let Some(label) = labels.get(id) {
            by_label.entry(label.as_str()).or_default().push(f);
        }
    }
    let mut names: Vec<&&str> = by_label.keys().collect();
    names.sort();
    let names: Vec<String> = names.into_iter().map(|s| s.to_string()).collect();

    println!("\n## Pulselessness on STILL (4.7)\n");
    println!(
        "  {:<10} {:>5} {:>9} {:>9} {:>9}",
        "label", "n", "mean conf", "max conf", "pulsed"
    );
    for label in &names {
        let set = &by_label[label.as_str()];
        let mean = set.iter().map(|f| f.beat_confidence as f64).sum::<f64>() / set.len() as f64;
        let max = set
            .iter()
            .map(|f| f.beat_confidence as f64)
            .fold(f64::NEG_INFINITY, f64::max);
        let pulsed = set.iter().filter(|f| f.has_pulse()).count();
        println!(
            "  {:<10} {:>5} {:>9.3} {:>9.3} {:>4} ({:>4.1}%)",
            label,
            set.len(),
            mean,
            max,
            pulsed,
            100.0 * pulsed as f64 / set.len() as f64
        );
    }
}

/// Task 4.6: the material with no ground truth at all. No beatgrid exists for
/// any of it, so the only check available is whether the estimate is musically
/// defensible on inspection — which is why these are printed rather than
/// scored. Selected by filename keyword, so the set is reproducible; the
/// judgement is not automatable.
fn report_hard_cases(
    features: &HashMap<TrackId, curria::features::AudioFeatures>,
    tracks: &HashMap<TrackId, Track>,
    labels: &HashMap<TrackId, String>,
) {
    /// Keywords naming traditions the tempogram has no right to handle well:
    /// syllabic vocal percussion, un-gridded hand drumming, and sustained
    /// material with no transients at all.
    const KEYWORDS: [&str; 12] = [
        "konnakol", "taiko", "bowl", "drone", "tabla", "djembe", "afro", "gong", "didg", "hang",
        "mantra", "chant",
    ];

    let mut rows: Vec<(f64, String, String, String, f32)> = Vec::new();
    for (id, f) in features {
        let Some(track) = tracks.get(id) else {
            continue;
        };
        let haystack = track.path().to_lowercase();
        if !KEYWORDS.iter().any(|k| haystack.contains(k)) {
            continue;
        }
        rows.push((
            f.beat_confidence as f64,
            labels.get(id).cloned().unwrap_or_else(|| "-".into()),
            track
                .path()
                .rsplit('/')
                .next()
                .unwrap_or(track.path())
                .to_string(),
            f.primary_tempo()
                .map(|b| format!("{b:.1}"))
                .unwrap_or_else(|| "none".into()),
            f.onset_rate,
        ));
    }
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());

    println!("\n## Hard cases, no ground truth (4.6)\n");
    println!(
        "  {:<8} {:>5} {:>7} {:>7}  track",
        "label", "conf", "bpm", "onset/s"
    );
    for (conf, label, name, bpm, onset_rate) in &rows {
        println!(
            "  {:<8} {:>5.2} {:>7} {:>7.1}  {}",
            label, conf, bpm, onset_rate, name
        );
    }
}

/// The estimator's tempo for a track, or `None` where it declined to report one.
fn pulsed_tempo(features: &curria::features::AudioFeatures) -> Option<f64> {
    features
        .has_pulse()
        .then(|| features.primary_tempo())
        .flatten()
        .map(|b| b as f64)
}

/// Load the reference tempos, building the table from tags and Traktor frames
/// the first time.
fn ensure_reference(
    library: &Library,
    tracks: &HashMap<TrackId, Track>,
) -> anyhow::Result<Vec<TempoReference>> {
    let lab = LabRepository::new(library.db().conn());
    let existing = lab.tempo_reference()?;
    if !existing.is_empty() {
        return Ok(existing);
    }

    eprintln!("Building the tempo reference table from tags and Traktor frames...");
    for track in tracks.values() {
        let traktor_bpm = traktor::beatgrid_bpm(Path::new(track.path()))
            .unwrap_or(None)
            .map(|b| b as f64);
        if track.tags.bpm.is_none() && traktor_bpm.is_none() {
            continue;
        }
        lab.upsert_tempo_reference(track.id(), track.tags.bpm, traktor_bpm)?;
    }
    lab.tempo_reference()
}

/// Manual label per track, for the per-label breakdown.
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

/// State the reference set's composition, so its agreement is not over-read.
fn describe_skew(
    reference: &[TempoReference],
    tracks: &HashMap<TrackId, Track>,
    labels: &HashMap<TrackId, String>,
) {
    let with_tag = reference.iter().filter(|r| r.tag_bpm.is_some()).count();
    let with_traktor = reference.iter().filter(|r| r.traktor_bpm.is_some()).count();
    let both = reference
        .iter()
        .filter(|r| r.tag_bpm.is_some() && r.traktor_bpm.is_some())
        .count();

    let mut formats: HashMap<String, usize> = HashMap::new();
    let mut by_label: HashMap<String, usize> = HashMap::new();
    for r in reference {
        if let Some(track) = tracks.get(&r.track_id) {
            let ext = Path::new(&track.path())
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("none")
                .to_lowercase();
            *formats.entry(ext).or_default() += 1;
        }
        if let Some(label) = labels.get(&r.track_id) {
            *by_label.entry(label.clone()).or_default() += 1;
        }
    }

    println!("## Reference set\n");
    println!(
        "  {} tracks carry at least one reference tempo: {} tag BPM, {} Traktor \
         beatgrids, {} both.",
        reference.len(),
        with_tag,
        with_traktor,
        both
    );
    let mut formats: Vec<(String, usize)> = formats.into_iter().collect();
    formats.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    println!(
        "  Formats: {}",
        formats
            .iter()
            .map(|(ext, n)| format!("{ext} {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let mut by_label: Vec<(String, usize)> = by_label.into_iter().collect();
    by_label.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    println!(
        "  Labels: {}",
        by_label
            .iter()
            .map(|(label, n)| format!("{label} {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// Agreement counts for one reference source.
#[derive(Default)]
struct Score {
    /// Reference tracks with a value from this source.
    total: usize,
    /// Of those, how many the estimator declined to give a tempo for.
    abstained: usize,
    /// Agreement with no scaling.
    raw: usize,
    /// Agreement allowing the D14 ratios.
    octave_corrected: usize,
    /// Agreement only after ×2 or ÷2 — a genuine octave error.
    octave_error: usize,
    /// Octave-corrected agreement counting *any* stored candidate, not only
    /// the strongest. The stored record is a list, so this is what a consumer
    /// reading all of it would see.
    any_candidate: usize,
}

impl Score {
    fn answered(&self) -> usize {
        self.total - self.abstained
    }

    fn octave_corrected_rate(&self) -> f64 {
        if self.answered() == 0 {
            return 0.0;
        }
        self.octave_corrected as f64 / self.answered() as f64
    }

    fn abstention_rate(&self) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        self.abstained as f64 / self.total as f64
    }

    fn print(&self, name: &str) {
        let pct = |n: usize| {
            if self.answered() == 0 {
                "     -".to_string()
            } else {
                format!("{:5.1}%", 100.0 * n as f64 / self.answered() as f64)
            }
        };
        println!(
            "{:<22} {:>5} {:>6.1}% {:>9} {:>9} {:>7} {:>8}",
            name,
            self.total,
            self.abstention_rate() * 100.0,
            pct(self.raw),
            pct(self.octave_corrected),
            pct(self.octave_error),
            pct(self.any_candidate),
        );
    }
}

/// Score the estimator against one reference source.
fn score(
    reference: &[TempoReference],
    features: &HashMap<TrackId, curria::features::AudioFeatures>,
    pick: impl Fn(&TempoReference) -> Option<f64>,
) -> Score {
    let mut score = Score::default();
    for r in reference {
        let Some(ref_bpm) = pick(r) else { continue };
        score.total += 1;

        let Some(f) = features.get(&r.track_id) else {
            score.abstained += 1;
            continue;
        };
        let Some(est) = pulsed_tempo(f) else {
            score.abstained += 1;
            continue;
        };

        let agrees =
            |value: f64, ratio: f64| ((value * ratio - ref_bpm) / ref_bpm).abs() <= TOLERANCE;
        if agrees(est, 1.0) {
            score.raw += 1;
        }
        if RATIOS.iter().any(|&ratio| agrees(est, ratio)) {
            score.octave_corrected += 1;
        }
        if !agrees(est, 1.0) && [2.0, 0.5].iter().any(|&ratio| agrees(est, ratio)) {
            score.octave_error += 1;
        }
        if f.tempo_candidates
            .iter()
            .any(|c| RATIOS.iter().any(|&ratio| agrees(c.bpm as f64, ratio)))
        {
            score.any_candidate += 1;
        }
    }
    score
}
