use std::sync::Arc;

use curria::{ListedTrack, SearchOutcome, SearchReport};

use super::track_list::TrackList;
use crate::workers::RequestId;

/// The latest search: what was asked, and the hits once they arrive.
#[derive(Default)]
pub struct Search {
    request: Option<RequestId>,
    query: String,
    hits: Option<Arc<Vec<ListedTrack>>>,
    no_embeddings: bool,
}

impl Search {
    pub fn awaiting(&mut self, request: RequestId, query: String) {
        self.request = Some(request);
        self.query = query;
        self.hits = None;
        self.no_embeddings = false;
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
        let hits = match report.outcome {
            SearchOutcome::NoEmbeddings => {
                self.no_embeddings = true;
                Vec::new()
            }
            SearchOutcome::Ranked(hits) => hits
                .iter()
                .filter_map(|hit| tracks.find(hit.result.track.id()).cloned())
                .collect(),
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::listed;

    fn report_ranking(tracks: &TrackList, ids: &[i64]) -> SearchReport {
        let hits = ids
            .iter()
            .map(|&id| curria::SearchHit {
                result: curria::search::SearchResult {
                    track: tracks.find(curria::catalog::TrackId(id)).unwrap().track.clone(),
                    score: 0.5,
                    matched_offset_secs: None,
                },
                computed: None,
                labels: Vec::new(),
                homogeneity: None,
            })
            .collect();
        SearchReport { notes: Vec::new(), outcome: SearchOutcome::Ranked(hits) }
    }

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

        let shown: Vec<_> = search.hits().unwrap().iter().map(|l| l.track.id().0).collect();
        assert_eq!(shown, vec![2]);
    }
}
