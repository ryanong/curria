use curria::{HomePlaylistEntry, HomePlaylistId};

use crate::workers::RequestId;

/// The home library's playlists.
#[derive(Default)]
pub struct Playlists {
    request: Option<RequestId>,
    entries: Vec<HomePlaylistEntry>,
    unavailable: Option<String>,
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

    pub fn entries(&self) -> &[HomePlaylistEntry] {
        &self.entries
    }

    pub fn find(&self, id: &HomePlaylistId) -> Option<&HomePlaylistEntry> {
        self.entries.iter().find(|entry| &entry.id == id)
    }

    pub fn unavailable(&self) -> Option<&str> {
        self.unavailable.as_deref()
    }
}
