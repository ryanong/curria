//! Answering for the song in the player, and what every rating
//! refreshes.

use curria::LabelOutcome;

use super::{Answer, LibraryState};
use crate::workers::{QueryCommand, RequestId, UpdateSignal};

impl LibraryState {
    /// Answer the player's question about the song that is loaded.
    pub fn answer_suggestion(&mut self, answer: Answer) {
        let Some(row) = self.playing_row() else {
            return;
        };
        let Some(suggestion) = row.suggestion else {
            return;
        };
        self.send_label(row.path, suggestion.tag, Some(answer.fit()));
    }

    pub(super) fn send_label(&mut self, path: String, label: String, fit: Option<u8>) -> RequestId {
        let request = self.take_request_id();
        self.queries.send(QueryCommand::Label {
            request,
            path,
            label,
            fit,
        });
        request
    }

    pub(super) fn labeled(&mut self, outcome: LabelOutcome) {
        let (LabelOutcome::Assigned { track_id, .. } | LabelOutcome::Rated { track_id, .. }) =
            outcome;
        self.new_songs.rated_elsewhere(track_id);
        self.rating_changed();
    }

    pub(super) fn rating_changed(&mut self) {
        self.refresh_selected_details();
        self.updates.send(UpdateSignal::Rated);
        self.genre_writes.write_queued();
        self.refresh_tracks();
    }
}
