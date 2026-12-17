use curria::{HomePlaylistEntry, HomePlaylistId};

use crate::workers::RequestId;

/// The home library's playlists, and a marking that needs the user to
/// decide what happens to the label's existing examples.
#[derive(Default)]
pub struct Playlists {
    request: Option<RequestId>,
    entries: Vec<HomePlaylistEntry>,
    unavailable: Option<String>,
    marking: Option<HomePlaylistId>,
    decision: Option<PendingDecision>,
}

/// A label already has positives outside the playlist being marked.
#[derive(Clone)]
pub struct PendingDecision {
    pub playlist: HomePlaylistId,
    pub label: String,
    pub outside: usize,
}

impl Playlists {
    pub fn awaiting(&mut self, request: RequestId) {
        self.request = Some(request);
    }

    pub fn receive(&mut self, request: RequestId, entries: Vec<HomePlaylistEntry>) {
        if self.request != Some(request) {
            return;
        }
        self.entries = entries;
        self.unavailable = None;
    }

    /// Listing failed, for example because no home library is chosen yet.
    pub fn fail(&mut self, request: RequestId, reason: String) {
        if self.request == Some(request) {
            self.unavailable = Some(reason);
        }
    }

    pub fn owns(&self, request: RequestId) -> bool {
        self.request == Some(request)
    }

    pub fn marking(&mut self, playlist: HomePlaylistId) {
        self.marking = Some(playlist);
        self.decision = None;
    }

    pub fn needs_decision(&mut self, label: String, outside: usize) {
        if let Some(playlist) = self.marking.take() {
            self.decision = Some(PendingDecision {
                playlist,
                label,
                outside,
            });
        }
    }

    pub fn marked(&mut self) {
        self.marking = None;
        self.decision = None;
    }

    pub fn entries(&self) -> &[HomePlaylistEntry] {
        &self.entries
    }

    pub fn unavailable(&self) -> Option<&str> {
        self.unavailable.as_deref()
    }

    pub fn decision(&self) -> Option<&PendingDecision> {
        self.decision.as_ref()
    }
}
