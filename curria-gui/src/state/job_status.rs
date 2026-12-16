use curria::ClassifyReport;

use crate::workers::{CancelFlag, JobId, JobKind, JobReport, JobUpdate};

/// The job in flight and how far it has got.
#[derive(Clone)]
pub struct RunningJob {
    pub id: JobId,
    pub kind: JobKind,
    pub cancel: CancelFlag,
    pub total_weight: u64,
    pub completed_weight: u64,
    pub note: Option<String>,
    pub warnings: Vec<String>,
}

impl RunningJob {
    pub fn new(id: JobId, kind: JobKind) -> Self {
        Self {
            id,
            kind,
            cancel: CancelFlag::default(),
            total_weight: 0,
            completed_weight: 0,
            note: None,
            warnings: Vec::new(),
        }
    }

    /// Completed fraction, or `None` before the job reports its size.
    pub fn fraction(&self) -> Option<f32> {
        (self.total_weight > 0).then(|| self.completed_weight as f32 / self.total_weight as f32)
    }

    pub fn record(&mut self, update: JobUpdate) {
        match update {
            JobUpdate::Started { total_weight } => self.total_weight = total_weight,
            JobUpdate::Advanced { completed_weight } => self.completed_weight = completed_weight,
            JobUpdate::Note(note) => self.note = Some(note),
            JobUpdate::Warning(warning) | JobUpdate::Error(warning) => self.warnings.push(warning),
        }
    }
}

pub fn job_name(kind: JobKind) -> &'static str {
    match kind {
        JobKind::Sync => "Sync",
        JobKind::Ingest { .. } => "Ingest",
        JobKind::Analyze { .. } => "Analyze",
        JobKind::Train => "Train",
        JobKind::Classify { .. } => "Classify",
    }
}

/// One line saying what a finished job did.
pub fn summarize(report: &JobReport) -> String {
    match report {
        JobReport::Synced(sync) => format!(
            "Sync: {} added, {} updated, {} missing from the home library",
            sync.added, sync.updated, sync.marked_absent
        ),
        JobReport::Ingested(ingest) => format!(
            "Ingest: {} of {} tracks embedded, {} failed",
            ingest.succeeded, ingest.total, ingest.failed
        ),
        JobReport::Analyzed(analyze) => format!(
            "Analyze: {} of {} tracks analysed, {} failed",
            analyze.succeeded, analyze.total, analyze.failed
        ),
        JobReport::Trained(train) => format!(
            "Train: {} labels trained on {} tracks",
            train.label_names.len(),
            train.trained_on
        ),
        JobReport::Classified(classify) => classify_summary(classify),
    }
}

/// Tracks skipped for want of an input are named, since nothing else in the
/// window says why they have no scores.
fn classify_summary(report: &ClassifyReport) -> String {
    let scored = format!("Classify: {} tracks scored", report.classified.len());
    match (report.missing_embeddings, report.missing_features) {
        (0, 0) => scored,
        (embeddings, 0) => format!("{scored}, {embeddings} skipped until Ingest is run"),
        (0, features) => format!("{scored}, {features} skipped until Analyze is run"),
        (embeddings, features) => format!(
            "{scored}, {} skipped until Ingest and Analyze are run",
            embeddings + features
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curria::Gate;

    #[test]
    fn a_classify_summary_says_what_skipped_tracks_need() {
        let report = ClassifyReport {
            uncalibrated: false,
            considered: 3,
            missing_embeddings: 3,
            missing_features: 0,
            classified: Vec::new(),
            label_counts: Default::default(),
            gate: Gate::Disabled,
        };

        assert_eq!(
            summarize(&JobReport::Classified(report)),
            "Classify: 0 tracks scored, 3 skipped until Ingest is run"
        );
    }
}
