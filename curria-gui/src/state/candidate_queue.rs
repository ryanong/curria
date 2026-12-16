use curria::Suggestions;
use curria::catalog::TrackId;

use crate::workers::RequestId;

/// The candidates suggested for one label, worked through one at a time.
#[derive(Default)]
pub struct CandidateQueue {
    request: Option<RequestId>,
    label: Option<String>,
    candidates: Vec<TrackId>,
    position: usize,
}

impl CandidateQueue {
    pub fn awaiting(&mut self, request: RequestId, label: String) {
        *self = Self { request: Some(request), label: Some(label), ..Self::default() };
    }

    pub fn receive(&mut self, request: RequestId, suggestions: Suggestions) {
        if self.request != Some(request) {
            return;
        }
        self.candidates = suggestions.candidates.into_iter().map(|(id, _)| id).collect();
        self.request = None;
    }

    pub fn owns(&self, request: RequestId) -> bool {
        self.request == Some(request)
    }

    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    pub fn is_loading(&self) -> bool {
        self.request.is_some()
    }

    pub fn current(&self) -> Option<TrackId> {
        self.candidates.get(self.position).copied()
    }

    pub fn remaining(&self) -> usize {
        self.candidates.len().saturating_sub(self.position)
    }

    pub fn advance(&mut self) {
        self.position += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advancing_makes_the_next_candidate_current() {
        let mut queue = CandidateQueue::default();
        queue.awaiting(RequestId(1), "techno".into());
        queue.receive(
            RequestId(1),
            Suggestions { labeled_examples: 3, candidates: vec![(TrackId(7), 0.9), (TrackId(8), 0.8)] },
        );

        queue.advance();

        assert_eq!(queue.current(), Some(TrackId(8)));
    }
}
