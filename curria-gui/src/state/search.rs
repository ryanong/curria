use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use curria::catalog::TrackId;
use curria::{
    ListedTrack, NameHit, NameSearch, ParsedQuery, SearchHit, SearchOutcome, SearchReport, Unwanted,
};

use super::names::NameIndex;
use super::search_reasons::{HitFacts, Interpretation, Reason, interpretation, reason};
use super::track_list::TrackList;
use crate::workers::{RequestId, SearchReach};

/// What the search box lists: name matches, sound results, or both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    All,
    Name,
    Feel,
}

impl Scope {
    pub const ALL: [Scope; 3] = [Self::All, Self::Name, Self::Feel];

    pub fn name(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Name => "Name",
            Self::Feel => "Feel",
        }
    }

    pub fn shows_names(self) -> bool {
        self != Self::Feel
    }

    pub fn shows_sounds(self) -> bool {
        self != Self::Name
    }
}

/// The latest search: what was typed, the names it matches, and the sound
/// hits once they arrive.
#[derive(Default)]
pub struct Search {
    request: Option<RequestId>,
    /// How far down the ranking the hits go.
    reach: SearchReach,
    query: String,
    /// What the library found, best first.
    found: Vec<SearchHit>,
    hits: Option<Arc<Vec<ListedTrack>>>,
    no_embeddings: bool,
    unreadable_words: bool,
    interpretation: Interpretation,
    /// Why each hit matched.
    reasons: HashMap<TrackId, Reason>,
    names: Vec<NameHit>,
    /// How the library read the unwanted terms, and the songs they leave out.
    read_unwanted: Option<(Vec<Unwanted>, HashSet<TrackId>)>,
    /// Not saved: each launch starts on All.
    scope: Scope,
}

impl Search {
    /// A query typed but not yet searched by sound.
    pub fn typed(&mut self, query: String) {
        let scope = self.scope;
        *self = Self {
            query,
            scope,
            ..Self::default()
        };
    }

    pub fn awaiting(&mut self, request: RequestId, query: String) {
        if query != self.query {
            self.typed(query);
        }
        self.request = Some(request);
        self.found.clear();
        self.hits = None;
        self.no_embeddings = false;
        self.unreadable_words = false;
        self.interpretation = Interpretation::default();
        self.reasons.clear();
    }

    pub fn reaching(&mut self, reach: SearchReach) {
        self.reach = reach;
    }

    pub fn reach(&self) -> SearchReach {
        self.reach
    }

    /// No search; the scope chosen stays.
    pub fn clear(&mut self) {
        self.typed(String::new());
    }

    pub fn choose_scope(&mut self, scope: Scope) {
        self.scope = scope;
    }

    pub fn scope(&self) -> Scope {
        self.scope
    }

    pub fn names(&self) -> &[NameHit] {
        &self.names
    }

    /// Match the query against every name, leaving out what its unwanted
    /// terms leave out. Until the library has read those terms, they are
    /// read here from the tags the window knows.
    pub fn match_names(&mut self, index: &NameIndex, tracks: &TrackList, sound_tags: &[String]) {
        let query = ParsedQuery::parse(&self.query);
        let (unwanted, unwanted_tracks) = match &self.read_unwanted {
            Some(read) => read.clone(),
            None => read_here(&query, tracks, sound_tags),
        };
        if self.read_unwanted.is_none() {
            self.interpretation = interpretation(&self.query, &unwanted);
        }
        self.names = NameSearch::new(&query, &unwanted, unwanted_tracks).run(index.all());
    }

    /// Take the hits for the latest query, in rank order, dropping results
    /// from any query since replaced.
    pub fn receive(&mut self, request: RequestId, report: SearchReport, tracks: &TrackList) {
        if self.request != Some(request) {
            return;
        }
        self.interpretation = interpretation(&self.query, &report.unwanted);
        self.read_unwanted = Some((report.unwanted.clone(), report.unwanted_tracks.clone()));
        self.found = match report.outcome {
            SearchOutcome::NoEmbeddings => {
                self.no_embeddings = true;
                Vec::new()
            }
            SearchOutcome::UnreadableWords => {
                self.unreadable_words = true;
                Vec::new()
            }
            SearchOutcome::Ranked(hits) => hits,
        };
        self.list_found(&report.unwanted, tracks);
    }

    /// Show the songs found as the library now has them, in the same order.
    pub fn reread_hits(&mut self, tracks: &TrackList) {
        if self.hits.is_none() {
            return;
        }
        if let Some((unwanted, _)) = self.read_unwanted.clone() {
            self.list_found(&unwanted, tracks);
        }
    }

    fn list_found(&mut self, unwanted: &[Unwanted], tracks: &TrackList) {
        let mut hits = Vec::new();
        self.reasons.clear();
        for hit in &self.found {
            let id = hit.result.track.id();
            let listed = tracks.find_unhidden(id);
            let facts = HitFacts {
                score: hit.result.score,
                computed: hit.computed.as_ref(),
                tempo: listed.map(|song| song.tempo).unwrap_or_default(),
                sound_tags: &hit.sound_tags,
            };
            self.reasons
                .insert(id, reason(&self.query, unwanted, &facts));
            hits.extend(listed.cloned());
        }
        self.hits = Some(Arc::new(hits));
    }

    pub fn owns(&self, request: RequestId) -> bool {
        self.request == Some(request)
    }

    /// A search that failed is no longer pending.
    pub fn fail(&mut self) {
        self.found.clear();
        self.hits = Some(Arc::default());
    }

    pub fn is_active(&self) -> bool {
        !self.query.is_empty()
    }

    /// Typed, but not yet searched by sound.
    pub fn awaits_sounds(&self) -> bool {
        self.is_active() && self.request.is_none()
    }

    /// Searched by sound, whether or not the hits have arrived.
    pub fn was_entered(&self) -> bool {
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

    /// Whether the words cannot be searched by sound, only as names.
    pub fn has_unreadable_words(&self) -> bool {
        self.unreadable_words
    }

    pub fn interpretation(&self) -> &Interpretation {
        &self.interpretation
    }

    pub fn reason_for(&self, track: TrackId) -> Option<&Reason> {
        self.reasons.get(&track)
    }
}

/// Personal tags read from the songs' labels; only a positive fit leaves a
/// song out, as in the library. Sound tags' songs are not known here.
fn read_here(
    query: &ParsedQuery,
    tracks: &TrackList,
    sound_tags: &[String],
) -> (Vec<Unwanted>, HashSet<TrackId>) {
    let unwanted = query.interpret_unwanted(&tracks.label_names(), sound_tags);
    let unwanted_tags: Vec<&str> = unwanted
        .iter()
        .filter_map(|term| match term {
            Unwanted::Tag(tag) => Some(tag.as_str()),
            Unwanted::SoundTag(_) | Unwanted::Sound(_) => None,
        })
        .collect();
    let left_out = tracks
        .all()
        .iter()
        .filter(|listed| {
            listed
                .labels
                .iter()
                .any(|label| label.is_positive() && unwanted_tags.contains(&label.name.as_str()))
        })
        .map(|listed| listed.track.id())
        .collect();
    (unwanted, left_out)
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
    fn words_that_cannot_be_searched_by_sound_are_said_to_be_so() {
        let mut search = Search::default();
        search.awaiting(RequestId(1), "ピアノ".into());
        let report = SearchReport {
            unwanted: Vec::new(),
            unwanted_tracks: HashSet::new(),
            outcome: SearchOutcome::UnreadableWords,
        };

        search.receive(RequestId(1), report, &TrackList::default());

        assert!(search.has_unreadable_words());
        assert!(!search.found_no_embeddings());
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
            search.interpretation().looking_for.as_deref(),
            Some("warm tribal drums")
        );
    }

    #[test]
    fn the_chosen_scope_stays_for_the_next_search() {
        let mut search = Search::default();
        search.typed("sunday drums".into());

        search.choose_scope(Scope::Name);
        search.typed("orion".into());

        assert_eq!(search.scope(), Scope::Name);
    }

    #[test]
    fn a_new_search_starts_on_all() {
        assert_eq!(Search::default().scope(), Scope::All);
    }
}
