//! Answering and tagging the song in the player, and what every rating
//! refreshes.

use curria::LabelOutcome;
use curria::catalog::TrackId;

use super::{Answer, LibraryState, Undoable, tag_to_add};
use crate::workers::{QueryCommand, RequestId, UpdateSignal};

impl LibraryState {
    /// The rating the user can take back, if they have made one.
    pub fn last_rating(&self) -> Option<&Undoable> {
        self.last_rating.as_ref()
    }

    /// Answer the player's question about the song that is loaded.
    pub fn answer_suggestion(&mut self, answer: Answer) {
        let Some(row) = self.playing_row() else {
            return;
        };
        let Some(suggestion) = row.suggestion else {
            return;
        };
        self.rate_loaded(row.id, row.path, suggestion.tag, Some(answer.fit()));
    }

    /// Add a tag, existing or new, to the song that is loaded.
    pub fn add_tag_to_playing(&mut self, typed: &str) {
        let Some(row) = self.playing_row() else {
            return;
        };
        let song_tags: Vec<String> = row.tags.iter().map(|tag| tag.name.clone()).collect();
        let Some(tag) = tag_to_add(self.tag_colours.names(), &song_tags, typed) else {
            return;
        };
        self.rate_loaded(row.id, row.path, tag, None);
    }

    /// Take back the player's latest answer or added tag.
    pub fn undo_last_rating(&mut self) {
        let Some(Undoable { track, tag }) = self.last_rating.take() else {
            return;
        };
        let request = self.take_request_id();
        self.queries.send(QueryCommand::UndoRating {
            request,
            track,
            label: tag,
        });
    }

    fn rate_loaded(&mut self, track: TrackId, path: String, tag: String, fit: Option<u8>) {
        self.last_rating = Some(Undoable {
            track,
            tag: tag.clone(),
        });
        self.send_label(path, tag, fit);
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
