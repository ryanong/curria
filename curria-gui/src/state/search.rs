use std::collections::HashMap;
use std::sync::Arc;

use curria::catalog::TrackId;
use curria::{ListedTrack, SearchOutcome, SearchReport};

use super::search_reasons::{HitFacts, interpretation, reason};
use super::track_list::TrackList;
use crate::workers::RequestId;

/// The latest search: what was asked, and the hits once they arrive.
#[derive(Default)]
pub struct Search {
    request: Option<RequestId>,
    query: String,
    hits: Option<Arc<Vec<ListedTrack>>>,
    no_embeddings: bool,
    /// What the query looked for and left out, one line each.
    interpretation: Vec<String>,
    /// A few words on why each hit matched.
    reasons: HashMap<TrackId, String>,
}

impl Search {
    pub fn awaiting(&mut self, request: RequestId, query: String) {
        self.request = Some(request);
        self.query = query;
        self.hits = None;
        self.no_embeddings = false;
        self.interpretation.clear();
        self.reasons.clear();
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Take the hits for the latest query, in rank order, dropping results
    /// from any query since replaced.
    pub fn receive(&mut self, request: RequestId, report: SearchReport, tracks: &TrackList) {
        if self.request != Some(request) {
            return;
        }
        self.interpretation = interpretation(&self.query, &report.unwanted);
        let hits = match report.outcome {
            SearchOutcome::NoEmbeddings => {
                self.no_embeddings = true;
                Vec::new()
            }
            SearchOutcome::Ranked(hits) => {
                self.reasons = hits
                    .iter()
                    .map(|hit| {
                        let id = hit.result.track.id();
                        let facts = HitFacts {
                            score: hit.result.score,
                            computed: hit.computed.as_ref(),
                            sound_tags: &hit.sound_tags,
                        };
                        (id, reason(&self.query, &report.unwanted, &facts))
                    })
                    .collect();
                hits.iter()
                    .filter_map(|hit| tracks.find(hit.result.track.id()).cloned())
                    .collect()
            }
        };
        self.hits = Some(Arc::new(hits));
    }

    pub fn owns(&self, request: RequestId) -> bool {
        self.request == Some(request)
    }

    /// A search that failed is no longer pending.
    pub fn fail(&mut self) {
        self.hits = Some(Arc::default());
    }

    pub fn is_active(&self) -> bool {
        self.request.is_some()
    }

    pub fn is_pending(&self) -> bool {
        self.request.is_some() && self.hits.is_none()
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn hits(&self) -> Option<&Arc<Vec<ListedTrack>>> {
        self.hits.as_ref()
    }

    pub fn found_no_embeddings(&self) -> bool {
        self.no_embeddings
    }

    pub fn interpretation(&self) -> &[String] {
        &self.interpretation
    }

    pub fn reason_for(&self, track: TrackId) -> Option<&str> {
        self.reasons.get(&track).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::{listed, report_ranking};

    #[test]
    fn only_the_latest_querys_results_are_shown() {
        let mut tracks = TrackList::default();
        tracks.awaiting(RequestId(1));
        tracks.receive(RequestId(1), vec![listed(1, &[]), listed(2, &[])]);
        let mut search = Search::default();
        search.awaiting(RequestId(2), "dark".into());
        search.awaiting(RequestId(3), "darker".into());

        search.receive(RequestId(2), report_ranking(&tracks, &[1]), &tracks);
        search.receive(RequestId(3), report_ranking(&tracks, &[2]), &tracks);

        let shown: Vec<_> = search
            .hits()
            .unwrap()
            .iter()
            .map(|l| l.track.id().0)
            .collect();
        assert_eq!(shown, vec![2]);
    }

    #[test]
    fn a_search_with_an_unwanted_sound_says_what_it_looked_for() {
        let mut tracks = TrackList::default();
        tracks.awaiting(RequestId(1));
        tracks.receive(RequestId(1), vec![listed(1, &[])]);
        let mut search = Search::default();
        search.awaiting(RequestId(2), "warm tribal drums -vocal".into());
        let mut report = report_ranking(&tracks, &[1]);
        report.unwanted = vec![curria::Unwanted::Sound("vocal".into())];

        search.receive(RequestId(2), report, &tracks);

        assert_eq!(
            search.interpretation(),
            [
                "Looked for \"warm tribal drums\"",
                "songs with vocal rank lower"
            ]
        );
    }
}
