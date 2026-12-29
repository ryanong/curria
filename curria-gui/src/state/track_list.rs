use super::counts::{counted, songs};
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use curria::ListedTrack;
use curria::catalog::TrackId;

use super::Narrowing;
use super::tag_songs::has_tag;
use crate::workers::RequestId;

/// Which songs the Filters menu keeps, beside the tag filter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SongFilter {
    #[default]
    Every,
    /// No personal tag the song belongs to, fully or partly, or is suggested for.
    Untagged,
    NotInASet,
}

impl SongFilter {
    pub const ALL: [SongFilter; 3] = [Self::Every, Self::Untagged, Self::NotInASet];

    pub fn name(self) -> &'static str {
        match self {
            Self::Every => "Every song",
            Self::Untagged => "Untagged",
            Self::NotInASet => "Not in a set",
        }
    }
}

/// Every track in the library, and the subset the filters show.
#[derive(Default)]
pub struct TrackList {
    request: Option<RequestId>,
    with_hidden: Arc<Vec<ListedTrack>>,
    /// Those the user has not hidden.
    all: Arc<Vec<ListedTrack>>,
    /// The artist or album the filters then work within.
    narrowing: Option<Narrowing>,
    label_filter: Option<String>,
    song_filter: SongFilter,
    /// The narrowing and filters are kept but hide nothing, as beside a set.
    filters_paused: bool,
    /// The songs in any set, for the Not in a set filter.
    in_sets: HashSet<TrackId>,
    shown: Arc<Vec<ListedTrack>>,
}

impl TrackList {
    /// Expect the list `request` will return, dropping any older one.
    pub fn awaiting(&mut self, request: RequestId) {
        self.request = Some(request);
    }

    /// Returns whether the list was the one expected.
    pub fn receive(&mut self, request: RequestId, tracks: Vec<ListedTrack>) -> bool {
        if self.request != Some(request) {
            return false;
        }
        self.with_hidden = Arc::new(tracks);
        self.all = without_hidden(&self.with_hidden);
        self.refilter();
        true
    }

    /// Keep only the songs of an artist or album, or every song with `None`.
    pub fn narrow_to(&mut self, narrowing: Option<Narrowing>) {
        self.narrowing = narrowing;
        self.refilter();
    }

    pub fn narrowing(&self) -> Option<&Narrowing> {
        self.narrowing.as_ref()
    }

    /// Whether only an artist's or album's songs are listed just now.
    pub fn is_narrowed(&self) -> bool {
        self.narrowing.is_some() && !self.filters_paused
    }

    /// Every song of the artist or album, whatever the filters hide.
    pub fn narrowed_songs(&self) -> Option<Vec<&ListedTrack>> {
        let narrowing = self.narrowing.as_ref()?;
        let songs = self.all.iter();
        Some(songs.filter(|song| narrowing.holds(&song.track)).collect())
    }

    pub fn filter_by_label(&mut self, label: Option<String>) {
        self.label_filter = label;
        self.refilter();
    }

    pub fn label_filter(&self) -> Option<&str> {
        self.label_filter.as_deref()
    }

    pub fn filter_songs(&mut self, filter: SongFilter) {
        self.song_filter = filter;
        self.refilter();
    }

    pub fn song_filter(&self) -> SongFilter {
        self.song_filter
    }

    /// Pause the filters or let them hide songs again. Returns whether that
    /// was a change.
    pub fn pause_filters(&mut self, paused: bool) -> bool {
        if self.filters_paused == paused {
            return false;
        }
        self.filters_paused = paused;
        self.refilter();
        true
    }

    /// The tag filter, unless it is paused.
    pub fn label_filter_in_force(&self) -> Option<&str> {
        self.label_filter().filter(|_| !self.filters_paused)
    }

    /// Keep the songs in sets current; refilters only when they changed.
    pub fn songs_in_sets(&mut self, songs: HashSet<TrackId>) {
        if self.in_sets == songs {
            return;
        }
        self.in_sets = songs;
        self.refilter();
    }

    pub fn shown(&self) -> &Arc<Vec<ListedTrack>> {
        &self.shown
    }

    /// `tracks` without those the narrowing and filters hide, in the same order.
    pub fn within_filter(&self, tracks: &Arc<Vec<ListedTrack>>) -> Arc<Vec<ListedTrack>> {
        let hides_nothing = self.narrowing.is_none()
            && self.label_filter.is_none()
            && self.song_filter == SongFilter::Every;
        if self.filters_paused || hides_nothing {
            return tracks.clone();
        }
        Arc::new(
            tracks
                .iter()
                .filter(|listed| self.keeps(listed))
                .cloned()
                .collect(),
        )
    }

    /// Whether the narrowing and filters show this song.
    pub fn keeps(&self, listed: &ListedTrack) -> bool {
        self.filters_paused || (self.is_within_narrowing(listed) && self.passes_filters(listed))
    }

    fn is_within_narrowing(&self, listed: &ListedTrack) -> bool {
        self.narrowing
            .as_ref()
            .is_none_or(|narrowing| narrowing.holds(&listed.track))
    }

    fn passes_filters(&self, listed: &ListedTrack) -> bool {
        let tagged = self
            .label_filter
            .as_ref()
            .is_none_or(|label| carries(listed, label));
        tagged && self.keeps_by_song_filter(listed)
    }

    fn keeps_by_song_filter(&self, listed: &ListedTrack) -> bool {
        match self.song_filter {
            SongFilter::Every => true,
            SongFilter::Untagged => !listed.labels.iter().any(|label| label.belongs()),
            SongFilter::NotInASet => !self.in_sets.contains(&listed.track.id()),
        }
    }

    /// Every song but the hidden ones.
    pub fn all(&self) -> &[ListedTrack] {
        &self.all
    }

    /// Every song, for what hidden ones still count in, such as teaching.
    pub fn with_hidden(&self) -> &[ListedTrack] {
        &self.with_hidden
    }

    /// The hidden songs, the one hidden latest first.
    pub fn hidden(&self) -> Vec<&ListedTrack> {
        let mut hidden: Vec<_> = self
            .with_hidden
            .iter()
            .filter(|listed| listed.is_hidden())
            .collect();
        hidden.sort_by(|a, b| b.hidden_at.cmp(&a.hidden_at));
        hidden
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

    /// How many songs have the tag `name`, fully or partly.
    pub fn count_with(&self, name: &str) -> usize {
        self.all
            .iter()
            .filter(|listed| has_tag(listed, name))
            .count()
    }

    /// The song, hidden or not, as sets and the player still have hidden ones.
    pub fn find(&self, id: TrackId) -> Option<&ListedTrack> {
        self.with_hidden
            .iter()
            .find(|listed| listed.track.id() == id)
    }

    /// The song, for a list that leaves hidden ones out.
    pub fn find_unhidden(&self, id: TrackId) -> Option<&ListedTrack> {
        self.find(id).filter(|listed| !listed.is_hidden())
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
        self.shown = self.within_filter(&self.all.clone());
    }
}

fn without_hidden(tracks: &Arc<Vec<ListedTrack>>) -> Arc<Vec<ListedTrack>> {
    if !tracks.iter().any(ListedTrack::is_hidden) {
        return tracks.clone();
    }
    let unhidden = tracks.iter().filter(|listed| !listed.is_hidden());
    Arc::new(unhidden.cloned().collect())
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
    fn untagged_keeps_songs_that_belong_to_no_personal_tag() {
        use crate::state::test_tracks::{with_fit, with_suggestion};
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.receive(
            RequestId(1),
            vec![
                with_fit(listed(1, &[]), "STILL", 4),
                with_fit(listed(2, &[]), "STILL", 1),
                with_suggestion(listed(3, &[]), "STILL"),
                listed(4, &[]),
            ],
        );

        list.filter_songs(SongFilter::Untagged);

        let shown: Vec<_> = list.shown().iter().map(|l| l.track.id()).collect();
        assert_eq!(shown, vec![TrackId(2), TrackId(4)]);
    }

    #[test]
    fn not_in_a_set_leaves_out_songs_in_any_set() {
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.receive(RequestId(1), vec![listed(1, &[]), listed(2, &[])]);
        list.songs_in_sets(HashSet::from([TrackId(1)]));

        list.filter_songs(SongFilter::NotInASet);

        let shown: Vec<_> = list.shown().iter().map(|l| l.track.id()).collect();
        assert_eq!(shown, vec![TrackId(2)]);
    }

    #[test]
    fn the_filters_work_within_an_artists_songs() {
        use crate::state::test_tracks::by;
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.receive(
            RequestId(1),
            vec![
                by(listed(1, &["techno"]), "Kora"),
                by(listed(2, &["house"]), "KORA"),
                by(listed(3, &["techno"]), "Harold Budd"),
            ],
        );
        list.filter_by_label(Some("techno".into()));

        list.narrow_to(Some(Narrowing::Artist("Kora".into())));

        let shown: Vec<_> = list.shown().iter().map(|l| l.track.id()).collect();
        assert_eq!(shown, vec![TrackId(1)]);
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
