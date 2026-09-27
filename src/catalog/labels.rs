//! Labels: the user's assignments, and the model's proposals alongside them.

/// Who put a label on a track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LabelSource {
    /// Assigned by the user. The ground truth, never a guess.
    Manual,
    /// Proposed by the classifier. `provisional` marks a prediction made by a
    /// model that had not proved itself ready for the label.
    Predicted { confidence: f64, provisional: bool },
}

/// One label on one track.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub name: String,
    pub source: LabelSource,
}

impl Label {
    pub fn is_manual(&self) -> bool {
        self.source == LabelSource::Manual
    }

    pub fn is_provisional(&self) -> bool {
        matches!(self.source, LabelSource::Predicted { provisional: true, .. })
    }
}

/// Rebuild a source from its stored columns.
pub(crate) fn from_columns(source: &str, confidence: f64, provisional: bool) -> LabelSource {
    match source {
        "manual" => LabelSource::Manual,
        _ => LabelSource::Predicted {
            confidence,
            provisional,
        },
    }
}
