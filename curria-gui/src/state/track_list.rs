use std::collections::BTreeSet;
use std::sync::Arc;

use curria::ListedTrack;
use curria::catalog::TrackId;

use crate::workers::RequestId;

/// Every track in the library, and the subset the label filter shows.
#[derive(Default)]
pub struct TrackList {
    request: Option<RequestId>,
    all: Arc<Vec<ListedTrack>>,
    label_filter: Option<String>,
    shown: Arc<Vec<ListedTrack>>,
}

impl TrackList {
    /// Expect the list `request` will return, dropping any older one.
    pub fn awaiting(&mut self, request: RequestId) {
        self.request = Some(request);
    }

    pub fn receive(&mut self, request: RequestId, tracks: Vec<ListedTrack>) {
        if self.request != Some(request) {
            return;
        }
        self.all = Arc::new(tracks);
        self.refilter();
    }

    pub fn filter_by_label(&mut self, label: Option<String>) {
        self.label_filter = label;
        self.refilter();
    }

    pub fn label_filter(&self) -> Option<&str> {
        self.label_filter.as_deref()
    }

    pub fn shown(&self) -> &Arc<Vec<ListedTrack>> {
        &self.shown
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn find(&self, id: TrackId) -> Option<&ListedTrack> {
        self.all.iter().find(|listed| listed.track.id() == id)
    }

    /// Every label any track carries, sorted.
    pub fn label_names(&self) -> Vec<String> {
        let names: BTreeSet<&str> = self
            .all
            .iter()
            .flat_map(|listed| listed.labels.iter().map(|label| label.name.as_str()))
            .collect();
        names.into_iter().map(str::to_string).collect()
    }

    fn refilter(&mut self) {
        self.shown = match &self.label_filter {
            None => self.all.clone(),
            Some(label) => Arc::new(
                self.all
                    .iter()
                    .filter(|listed| listed.labels.iter().any(|l| &l.name == label))
                    .cloned()
                    .collect(),
            ),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::listed;

    #[test]
    fn filtering_by_label_shows_only_tracks_carrying_it() {
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.receive(RequestId(1), vec![listed(1, &["techno"]), listed(2, &["house"])]);

        list.filter_by_label(Some("techno".into()));

        let shown: Vec<_> = list.shown().iter().map(|l| l.track.id()).collect();
        assert_eq!(shown, vec![TrackId(1)]);
    }

    #[test]
    fn a_list_from_an_older_request_is_dropped() {
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.awaiting(RequestId(2));

        list.receive(RequestId(1), vec![listed(1, &[])]);

        assert_eq!(list.len(), 0);
    }
}
