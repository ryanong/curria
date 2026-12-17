//! Renderings shared by more than one command, or by the research harnesses.

use crate::modeling::evaluation::EvalReport;

/// Print the report, always alongside its caveats, so a lower but
/// trustworthy number is not misread as a regression.
pub fn print_eval_report(report: &EvalReport, heading: &str) {
    println!("\n{heading}");
    println!("  train / held-out: {} / {}", report.n_train, report.n_test);
    println!(
        "  in-sample top-1:       {:>6.1}%",
        report.in_sample * 100.0
    );
    println!("  overall held-out top-1: {:>6.1}%", report.overall * 100.0);
    println!(
        "  train/held-out gap:    {:>6.1} pp",
        (report.in_sample - report.overall) * 100.0
    );
    println!(
        "  majority-label floor:   {:>6.1}%",
        report.majority_baseline * 100.0
    );

    println!("\n  By file format (divergence ⇒ model is reading provenance):");
    println!("  {:<12} {:>6} {:>10}", "Format", "n", "Accuracy");
    for stratum in &report.by_format {
        println!(
            "  {:<12} {:>6} {:>9.1}%",
            stratum.name,
            stratum.n,
            stratum.accuracy * 100.0
        );
    }
    if let Some(gap) = EvalReport::max_gap(&report.by_format, 10) {
        println!("  max format gap: {:.1} pp", gap * 100.0);
    }

    println!("\n  By duration bucket (divergence ⇒ duration-dependent noise):");
    println!("  {:<12} {:>6} {:>10}", "Duration", "n", "Accuracy");
    for stratum in &report.by_duration {
        println!(
            "  {:<12} {:>6} {:>9.1}%",
            stratum.name,
            stratum.n,
            stratum.accuracy * 100.0
        );
    }
    if let Some(gap) = EvalReport::max_gap(&report.by_duration, 10) {
        println!("  max duration gap: {:.1} pp", gap * 100.0);
    }

    println!("\n  Per label (recall is the headline; precision and the label's");
    println!("  chance baseline are shown so a weak label cannot hide):");
    println!(
        "  {:<16} {:>6} {:>10} {:>10} {:>11} {:>11}",
        "Label", "n", "Precision", "Recall", "Baseline", "vs base"
    );
    for m in &report.per_label {
        let flag = if m.recall - m.prevalence_baseline < 0.25 {
            "  <- weak"
        } else {
            ""
        };
        println!(
            "  {:<16} {:>6} {:>9.1}% {:>9.1}% {:>10.1}% {:>+9.1} pp{}",
            m.name,
            m.n_test_positive,
            m.precision * 100.0,
            m.recall * 100.0,
            m.prevalence_baseline * 100.0,
            (m.recall - m.prevalence_baseline) * 100.0,
            flag,
        );
    }
}
