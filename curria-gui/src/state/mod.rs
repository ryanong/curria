//! What the window shows, kept current from worker events. Views read it
//! and ask it to send commands; they never touch a `Library`. Nothing here
//! depends on the toolkit.

mod candidate_queue;
mod job_status;
mod learning;
mod notices;
mod playlists;
mod search;
#[cfg(test)]
mod test_tracks;
mod track_list;

use std::sync::Arc;

use curria::catalog::TrackId;
use curria::{ExistingExamples, HomePlaylistId, LabelOutcome, ListedTrack, MarkOutcome, TrackOrder, WriteReport};

pub use candidate_queue::CandidateQueue;
pub use job_status::{RunningJob, job_name, summarize};
pub use learning::Learning;
pub use notices::{Notice, describe};
pub use playlists::{PendingDecision, Playlists};
pub use search::Search;
pub use track_list::TrackList;

use crate::workers::{
    Event, JobCommand, JobId, JobKind, JobWorker, QueryCommand, QueryWorker, RequestId, UpdateSignal,
    UpdateWorker,
};

/// The fit a candidate gets when the user says it belongs, or doesn't.
const ACCEPTED_FIT: u8 = 5;
const REJECTED_FIT: u8 = 1;

pub struct LibraryState {
    queries: QueryWorker,
    jobs: JobWorker,
    updates: UpdateWorker,
    next_id: u64,
    tracks: TrackList,
    search: Search,
    selected: Option<TrackId>,
    queue: CandidateQueue,
    playlists: Playlists,
    running_job: Option<RunningJob>,
    learning: Learning,
    notices: Vec<Notice>,
}

impl LibraryState {
    pub fn new(queries: QueryWorker, jobs: JobWorker, updates: UpdateWorker) -> Self {
        Self {
            queries,
            jobs,
            updates,
            next_id: 0,
            tracks: TrackList::default(),
            search: Search::default(),
            selected: None,
            queue: CandidateQueue::default(),
            playlists: Playlists::default(),
            running_job: None,
            learning: Learning::default(),
            notices: Vec::new(),
        }
    }

    // ── Reading ─────────────────────────────────────────────────────────

    pub fn tracks(&self) -> &TrackList {
        &self.tracks
    }

    pub fn search(&self) -> &Search {
        &self.search
    }

    /// The rows the table shows: search hits while a search is active,
    /// otherwise the label-filtered library.
    pub fn shown_tracks(&self) -> Arc<Vec<ListedTrack>> {
        match self.search.hits() {
            Some(hits) => hits.clone(),
            None if self.search.is_active() => Arc::default(),
            None => self.tracks.shown().clone(),
        }
    }

    pub fn selected_track(&self) -> Option<&ListedTrack> {
        self.selected.and_then(|id| self.tracks.find(id))
    }

    pub fn queue(&self) -> &CandidateQueue {
        &self.queue
    }

    pub fn current_candidate(&self) -> Option<&ListedTrack> {
        self.queue.current().and_then(|id| self.tracks.find(id))
    }

    pub fn playlists(&self) -> &Playlists {
        &self.playlists
    }

    pub fn running_job(&self) -> Option<&RunningJob> {
        self.running_job.as_ref()
    }

    pub fn learning(&self) -> &Learning {
        &self.learning
    }

    /// Notices not yet shown; the window shows each once.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    // ── Browsing and search ─────────────────────────────────────────────

    /// Fetch the list again; an older list still in flight is dropped.
    pub fn refresh_tracks(&mut self) {
        let request = self.take_request_id();
        self.tracks.awaiting(request);
        self.queries.send(QueryCommand::ListTracks { request, label: None, order: TrackOrder::Id });
    }

    pub fn filter_by_label(&mut self, label: Option<String>) {
        self.tracks.filter_by_label(label);
    }

    /// Search within the label filter; an empty query clears the search.
    pub fn search_for(&mut self, query: String) {
        let query = query.trim().to_string();
        if query.is_empty() {
            self.search.clear();
            return;
        }
        let request = self.take_request_id();
        let label = self.tracks.label_filter().map(str::to_string);
        self.search.awaiting(request, query.clone());
        self.queries.send(QueryCommand::Search { request, query, label });
    }

    pub fn clear_search(&mut self) {
        self.search.clear();
    }

    pub fn select(&mut self, id: TrackId) {
        self.selected = Some(id);
    }

    // ── Labelling ───────────────────────────────────────────────────────

    pub fn label_selected(&mut self, label: String, fit: Option<u8>) {
        let Some(path) = self.selected_track().map(|listed| listed.track.path().to_string()) else {
            return;
        };
        self.send_label(path, label, fit);
    }

    pub fn work_through_candidates(&mut self, label: String) {
        let request = self.take_request_id();
        self.queue.awaiting(request, label.clone());
        self.queries.send(QueryCommand::Suggest { request, label });
    }

    pub fn accept_candidate(&mut self) {
        self.judge_candidate(ACCEPTED_FIT);
    }

    pub fn reject_candidate(&mut self) {
        self.judge_candidate(REJECTED_FIT);
    }

    pub fn skip_candidate(&mut self) {
        self.queue.advance();
    }

    fn judge_candidate(&mut self, fit: u8) {
        let (Some(listed), Some(label)) = (self.current_candidate(), self.queue.label()) else {
            return;
        };
        let (path, label) = (listed.track.path().to_string(), label.to_string());
        self.send_label(path, label, Some(fit));
        self.queue.advance();
    }

    fn send_label(&mut self, path: String, label: String, fit: Option<u8>) {
        let request = self.take_request_id();
        self.queries.send(QueryCommand::Label { request, path, label, fit });
    }

    // ── Training playlists ──────────────────────────────────────────────

    pub fn refresh_playlists(&mut self) {
        let request = self.take_request_id();
        self.playlists.awaiting(request);
        self.queries.send(QueryCommand::ListPlaylists { request });
    }

    /// Mark a playlist as training for the label named after it.
    pub fn mark_playlist(&mut self, playlist: HomePlaylistId, existing: Option<ExistingExamples>) {
        let request = self.take_request_id();
        self.playlists.marking(playlist.clone());
        self.queries.send(QueryCommand::MarkTrainingPlaylist { request, playlist, label: None, existing });
    }

    pub fn unmark_playlist(&mut self, label: String) {
        let request = self.take_request_id();
        self.queries.send(QueryCommand::UnmarkTrainingPlaylist { request, label });
    }

    /// Create an empty playlist in the home library, ignoring a blank name.
    pub fn create_playlist(&mut self, name: String) {
        let name = name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let request = self.take_request_id();
        self.queries.send(QueryCommand::CreatePlaylist { request, name });
    }

    // ── Jobs ────────────────────────────────────────────────────────────

    /// Start a job unless one is already running; jobs run one at a time.
    pub fn start_job(&mut self, kind: JobKind) {
        if self.running_job.is_some() {
            return;
        }
        let job = RunningJob::new(JobId(self.take_id()), kind);
        self.jobs.send(JobCommand { job: job.id, kind, cancel: job.cancel.clone() });
        self.running_job = Some(job);
    }

    pub fn cancel_job(&self) {
        if let Some(job) = &self.running_job {
            job.cancel.cancel();
        }
    }

    // ── Learning ────────────────────────────────────────────────────────

    /// Measure whether more examples would help each label.
    pub fn request_full_check(&self) {
        self.updates.send(UpdateSignal::FullCheckRequested);
    }

    /// The user is working, so a check that waited for them to leave stops.
    pub fn user_is_active(&self) {
        self.updates.send(UpdateSignal::Active);
    }

    // ── Events ──────────────────────────────────────────────────────────

    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Tracks { request, tracks } => self.tracks.receive(request, tracks),
            Event::SearchResults { request, report } => self.search.receive(request, report, &self.tracks),
            Event::Suggestions { request, suggestions, .. } => self.queue.receive(request, suggestions),
            Event::Labeled { outcome, .. } => self.labeled(outcome),
            Event::Playlists { request, playlists } => self.playlists.receive(request, playlists),
            Event::Marked { outcome, .. } => self.marked(outcome),
            Event::Unmarked { label, withdrawn, .. } => {
                self.inform(format!("'{label}' is no longer trained from a playlist ({withdrawn} examples withdrawn)"));
                self.refresh_after_catalog_change();
            }
            Event::PlaylistCreated { name, report, .. } => {
                self.inform(created_message(&name, &report));
                self.refresh_playlists();
            }
            Event::Error { request, error } => self.query_failed(request, error),
            Event::JobProgress { update, .. } => {
                if let Some(job) = &mut self.running_job {
                    job.record(update);
                }
            }
            Event::JobFinished { report, .. } => {
                self.inform(summarize(&report));
                self.end_job();
            }
            Event::JobCancelled { .. } => {
                self.inform(format!("{} was cancelled", self.running_job_name()));
                self.end_job();
            }
            Event::JobFailed { error, .. } => {
                self.notices.push(Notice::Error(describe(&error)));
                self.end_job();
            }
            Event::Updating { check } => self.learning = Learning::Updating(check),
            Event::Updated { .. } => {
                self.learning = Learning::Updated;
                self.refresh_tracks();
            }
            Event::UpdateStopped => self.learning = Learning::Waiting,
            Event::UpdateFailed { error } => self.learning = Learning::Failed(describe(&error)),
        }
    }

    fn labeled(&mut self, outcome: LabelOutcome) {
        let (LabelOutcome::Assigned { track_id, .. } | LabelOutcome::Rated { track_id, .. }) = outcome;
        self.selected.get_or_insert(track_id);
        self.updates.send(UpdateSignal::Rated);
        self.refresh_tracks();
    }

    fn marked(&mut self, outcome: MarkOutcome) {
        match outcome {
            MarkOutcome::Linked { label } => {
                self.playlists.marked();
                self.inform(format!("Training '{label}' from its playlist"));
                self.refresh_after_catalog_change();
            }
            MarkOutcome::NeedsDecision { label, outside } => {
                self.playlists.needs_decision(label, outside.len());
            }
        }
    }

    fn query_failed(&mut self, request: RequestId, error: anyhow::Error) {
        let message = describe(&error);
        if self.playlists.owns(request) {
            self.playlists.fail(request, message);
            return;
        }
        if self.search.owns(request) {
            self.search.fail();
        }
        self.notices.push(Notice::Error(message));
    }

    /// A job may have changed any track or playlist, so both are fetched again.
    fn end_job(&mut self) {
        self.running_job = None;
        self.refresh_after_catalog_change();
    }

    fn refresh_after_catalog_change(&mut self) {
        self.refresh_tracks();
        self.refresh_playlists();
    }

    fn running_job_name(&self) -> &'static str {
        self.running_job.as_ref().map_or("The job", |job| job_name(job.kind))
    }

    fn inform(&mut self, message: String) {
        self.notices.push(Notice::Info(message));
    }

    fn take_request_id(&mut self) -> RequestId {
        RequestId(self.take_id())
    }

    fn take_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

fn created_message(name: &str, report: &WriteReport) -> String {
    match &report.backup {
        Some(backup) => format!("Created playlist '{name}' (home library backed up to {})", backup.display()),
        None => format!("Created playlist '{name}'"),
    }
}
