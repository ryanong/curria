//! Taking in what the workers report.

use curria::MarkOutcome;
use curria::catalog::rewrite_genres::GenreWriteReport;

use super::{Learning, LibraryState, Notice, describe, songs};
use crate::workers::{Event, JobUpdate, RequestId};

impl LibraryState {
    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Tracks { request, tracks } => {
                if self.tracks.receive(request, tracks) {
                    self.suggestions_after_library_read();
                    self.search.reread_hits(&self.tracks);
                }
                self.names.fold_songs(self.tracks.all());
                self.match_names();
            }
            Event::SearchResults { request, report } => {
                self.search.receive(request, report, &self.tracks);
                self.match_names();
            }
            Event::SearchReady => self.search_ready(),
            Event::ClosestSongs { request, closest } => self.closest_songs_found(request, closest),
            Event::TracksRated { request, tracks } => self.draft_answers_saved(request, tracks),
            Event::Readiness {
                request,
                assessment,
                examples_needed,
            } => self
                .tag_readiness
                .receive(request, assessment, examples_needed),
            Event::Tags {
                tags,
                ignored_genres,
                ..
            } => {
                self.tag_colours.know(tags);
                self.ignored_genres = ignored_genres;
            }
            Event::Unrated { request, songs } => {
                let (reviewing, before) = (self.is_reviewing(), self.open_new_song());
                self.new_songs
                    .receive(request, songs, &self.tracks, reviewing);
                // The first song waits for the user to press play.
                if before.is_some() {
                    self.play_open_song_unless(before);
                }
            }
            Event::RatingUndone { request, .. } => {
                self.suggested_answer_saved(request);
                self.rating_changed();
            }
            Event::RatedTogether { .. } | Event::RatingsUndone { .. } => self.rating_changed(),
            Event::Playback(event) => self.playback_happened(event),
            Event::Media(command) => self.answer_media(command),
            Event::Suggestions {
                request,
                suggestions,
                ..
            } => self.closest_to_tag_found(request, suggestions),
            Event::Labeled { request, outcome } => {
                self.suggested_answer_saved(request);
                self.labeled(outcome)
            }
            Event::Playlists { request, playlists } => self.playlists.receive(request, playlists),
            Event::Marked { request, outcome } => {
                self.genre_writes.write_queued();
                self.marked(request, outcome)
            }
            Event::Unmarked {
                label, withdrawn, ..
            } => {
                self.genre_writes.write_queued();
                self.inform(format!(
                    "No playlist teaches {label} now. {} no longer tagged {label}.",
                    match withdrawn {
                        1 => "1 song is".into(),
                        count => format!("{} are", songs(count)),
                    }
                ));
                self.refresh_after_catalog_change();
                self.refresh_sources();
            }
            Event::Standing { request, standing } => self.standing_reviewed(request, standing),
            Event::ImportToReview {
                playlists,
                genres,
                examples_needed,
                ..
            } => self.import_to_review(playlists, genres, examples_needed),
            Event::ImportReviewed { .. } => self.import_reviewed(),
            Event::WaitingChanges {
                request,
                changes,
                blocked_by,
            } => self.changes_listed(request, changes, blocked_by),
            Event::HomeChosen { report, .. } => self.home_chosen(&report),
            Event::SetSent { name, .. } => self.set_sent(&name),
            Event::SetOpened {
                request,
                entries,
                folders,
                set,
                names,
            } => self.set_opened(request, entries, folders, set, names),
            Event::SetsArranged {
                request,
                entries,
                folders,
            } => self.sets_arranged(request, entries, folders),
            Event::SetSaved { .. } => self.refresh_sets(),
            Event::SongAdded {
                song,
                target,
                added,
                ..
            } => self.song_added(song, &target, added),
            Event::WhereToAdd {
                request,
                latest,
                sounds,
            } => self.where_to_add_arrived(request, latest, sounds),
            Event::AddUndone {
                added, is_undone, ..
            } => self.add_undone(&added, is_undone),
            Event::SongHidden { song, .. } => self.song_hidden(song),
            Event::SongShownAgain { .. } => self.song_shown_again(),
            Event::NextSongsRanked {
                request,
                key,
                ranked,
            } => self.next_songs_ranked(request, key, ranked),
            Event::SoundTagCounts { request, counts } => {
                self.sounds.receive_counts(request, counts);
                self.sound_tags_known();
            }
            Event::SoundsSuggested { request, suggested } => {
                self.sounds_suggested(request, suggested)
            }
            Event::SoundFound { request, found } => self.sound_found(request, found),
            Event::SoundSongs { request, songs } => {
                if self.sounds.receive_songs(request, songs) {
                    self.suggestions_after_sound_read();
                }
            }
            Event::NearMisses { request, songs } => self.near_misses_found(request, songs),
            Event::SoundChanged { request } => self.sound_changed(request),
            Event::SongDetails { request, details } => self.song_details_arrived(request, details),
            Event::TempoChosen { .. } => self.tempo_chosen(),
            Event::SettingsRead { request, facts } => self.settings_read(request, facts),
            Event::RedoRequested { .. } => self.update_library(),
            Event::BpmWritesQueued { songs, .. } => self.bpm_writes_queued(songs),
            Event::Error { request, error } => self.query_failed(request, error),
            Event::TagRenamed { from, to, .. } => self.tag_renamed(&from, to),
            Event::TagDeleted { tag, songs, .. } => self.tag_deleted(&tag, songs),
            Event::WritingGenres { songs } => self.inform(format!(
                "Writing tags into the genre of {songs} songs' files…"
            )),
            Event::GenresWritten { report } => self.genres_written(report),
            Event::GenreWritesFailed { error } => {
                self.warn(format!("Could not write tags into genres: {error:#}"))
            }
            Event::JobProgress { update, .. } => {
                if matches!(update, JobUpdate::Step(_)) {
                    self.reread_open_set();
                }
                if let Some(job) = &mut self.running_job {
                    job.record(update);
                }
            }
            Event::JobFinished { report, .. } => {
                self.job_reported(&report);
                self.end_job();
            }
            Event::JobCancelled { .. } => {
                self.job_ended_early(None);
                self.end_job();
            }
            Event::JobFailed { error, .. } => {
                self.job_ended_early(Some(describe(&error)));
                self.end_job();
            }
            Event::Updating { check } => self.learning = Learning::Updating(check),
            Event::Updated { .. } => {
                self.learning = Learning::Updated;
                self.genre_writes.write_queued();
                self.refresh_tracks();
                self.refresh_readiness();
                self.refresh_sources();
                self.reread_sounds();
            }
            Event::UpdateStopped => self.learning = Learning::Waiting,
            Event::UpdateFailed { error } => self.learning = Learning::Failed(describe(&error)),
            Event::ModelFilesMissing { names } => self.model_files_missing(names),
            Event::ModelFileProgress { name, progress } => self.models.progressed(name, progress),
            Event::ModelFileDownloaded { name } => self.model_file_downloaded(name),
            Event::ModelDownloadFailed { name, error } => {
                self.models.failed(name, describe(&error))
            }
            Event::ModelsUnreachable { error } => self.warn(describe(&error)),
        }
        self.rebuild_shown();
    }

    fn marked(&mut self, request: RequestId, outcome: MarkOutcome) {
        if self.draft_owns(request) {
            return self.draft_playlist_marked(outcome);
        }
        self.teacher_marked(outcome);
    }

    fn query_failed(&mut self, request: RequestId, error: anyhow::Error) {
        let message = describe(&error);
        if self.playlists.owns(request) {
            self.playlists.fail(request, message);
            return;
        }
        if self.suggestions_failed(request) {
            return;
        }
        if let Some(draft) = self.tag_draft.as_mut() {
            draft.failed(request);
        }
        self.adding_teacher_failed(request);
        self.import_review_failed(request);
        if self.confirmation_failed(request) {
            self.refresh_tracks();
        }
        if self.search.owns(request) {
            self.search.fail();
        }
        if self.sounds.owns(request) {
            self.sounds.fail();
        }
        self.sound_finder.failed(request);
        self.notices.push(Notice::Error(message));
    }

    /// Files that could not be written are tried again on the next sync.
    fn genres_written(&mut self, report: GenreWriteReport) {
        let Some(first) = report.failed.first() else {
            return;
        };
        let files = match report.failed.len() {
            1 => format!("The genre of {} could not be written", first.path.display()),
            count => format!("The genre of {count} files could not be written"),
        };
        self.warn(format!(
            "{files}. Your tags are kept, and it is tried again on the next sync."
        ));
    }
}
