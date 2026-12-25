use super::counts::{counted, songs};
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

    /// `tracks` without those the tag filter hides, in the same order.
    pub fn within_filter(&self, tracks: &Arc<Vec<ListedTrack>>) -> Arc<Vec<ListedTrack>> {
        let Some(label) = &self.label_filter else {
            return tracks.clone();
        };
        Arc::new(
            tracks
                .iter()
                .filter(|listed| carries(listed, label))
                .cloned()
                .collect(),
        )
    }

    pub fn all(&self) -> &[ListedTrack] {
        &self.all
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// `1,011 songs · 86 hours`: songs with no known length add nothing.
    pub fn summary(&self) -> String {
        let seconds: f64 = self
            .all
            .iter()
            .filter_map(|listed| listed.track.source.duration_secs)
            .sum();
        let hours = (seconds / 3600.0) as usize;
        format!("{} · {}", songs(self.all.len()), counted(hours, "hour"))
    }

    /// How many songs carry `label`, partly or fully.
    pub fn count_carrying(&self, label: &str) -> usize {
        self.all
            .iter()
            .filter(|listed| carries(listed, label))
            .count()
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
                    .filter(|listed| carries(listed, label))
                    .cloned()
                    .collect(),
            ),
        };
    }
}

fn carries(listed: &ListedTrack, label: &str) -> bool {
    listed.labels.iter().any(|l| l.name == label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::listed;

    #[test]
    fn the_summary_counts_whole_hours_of_songs() {
        let mut list = TrackList::default();
        let mut long = listed(1, &[]);
        long.track.source.duration_secs = Some(3.0 * 3600.0 - 1.0);
        let mut short = listed(2, &[]);
        short.track.source.duration_secs = Some(600.0);
        list.awaiting(RequestId(1));
        list.receive(RequestId(1), vec![long, short, listed(3, &[])]);

        assert_eq!(list.summary(), "3 songs · 3 hours");
    }

    #[test]
    fn filtering_by_label_shows_only_tracks_carrying_it() {
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.receive(
            RequestId(1),
            vec![listed(1, &["techno"]), listed(2, &["house"])],
        );

        list.filter_by_label(Some("techno".into()));

        let shown: Vec<_> = list.shown().iter().map(|l| l.track.id()).collect();
        assert_eq!(shown, vec![TrackId(1)]);
    }

    #[test]
    fn search_hits_within_a_tag_filter_keep_their_rank() {
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.receive(
            RequestId(1),
            vec![
                listed(1, &["techno"]),
                listed(2, &["house"]),
                listed(3, &["techno"]),
            ],
        );
        list.filter_by_label(Some("techno".into()));
        let hits = Arc::new(vec![
            listed(3, &["techno"]),
            listed(2, &["house"]),
            listed(1, &["techno"]),
        ]);

        let shown: Vec<_> = list
            .within_filter(&hits)
            .iter()
            .map(|l| l.track.id())
            .collect();

        assert_eq!(shown, vec![TrackId(3), TrackId(1)]);
    }

    #[test]
    fn a_list_from_an_older_request_is_dropped() {
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.awaiting(RequestId(2));

        list.receive(RequestId(1), vec![listed(1, &[])]);

        assert!(list.is_empty());
    }
}
