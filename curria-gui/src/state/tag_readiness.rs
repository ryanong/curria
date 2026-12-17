use std::collections::HashMap;

use curria::ReadinessAssessment;
use curria::modeling::readiness::{CurveFindings, ReadinessBar, ReadinessVerdict};

use super::tag_standing::Evidence;
use crate::workers::RequestId;

/// What the latest readiness check found for each tag.
pub struct TagReadiness {
    request: Option<RequestId>,
    verdicts: HashMap<String, ReadinessVerdict>,
    curve_findings: HashMap<String, CurveFindings>,
    examples_needed: usize,
}

impl Default for TagReadiness {
    fn default() -> Self {
        Self {
            request: None,
            verdicts: HashMap::new(),
            curve_findings: HashMap::new(),
            examples_needed: ReadinessBar::default().min_examples,
        }
    }
}

impl TagReadiness {
    pub fn awaiting(&mut self, request: RequestId) {
        self.request = Some(request);
    }

    pub fn receive(
        &mut self,
        request: RequestId,
        assessment: ReadinessAssessment,
        examples_needed: usize,
    ) {
        if self.request != Some(request) {
            return;
        }
        self.examples_needed = examples_needed;
        (self.verdicts, self.curve_findings) = match assessment {
            ReadinessAssessment::Measured {
                verdicts,
                curve_findings,
                ..
            } => (by_label(verdicts), curve_findings),
            ReadinessAssessment::NoModel | ReadinessAssessment::Unmeasured { .. } => {
                Default::default()
            }
        };
    }

    pub fn examples_needed(&self) -> usize {
        self.examples_needed
    }

    pub fn evidence_for(&self, tag: &str) -> Evidence<'_> {
        Evidence {
            verdict: self.verdicts.get(tag),
            trend: self.curve_findings.get(tag).map(|findings| findings.trend),
            examples_needed: self.examples_needed,
        }
    }
}

fn by_label(verdicts: Vec<ReadinessVerdict>) -> HashMap<String, ReadinessVerdict> {
    verdicts
        .into_iter()
        .map(|verdict| (verdict.label.clone(), verdict))
        .collect()
}
