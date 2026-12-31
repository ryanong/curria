//! Fast questions and changes, answered one at a time.

mod commands;
mod lookups;
mod sounds;

use std::thread::{self, JoinHandle};

use anyhow::Result;
use curria::modeling::suggest_candidates::SUGGESTION_LIMIT;
use curria::sets::{SetEntry, SetFolder};
use curria::{FoundSound, Library, TextEncoder};

use super::events::{Event, RequestId};
use crate::state::Redo;
use lookups::{
    apply_import_review, arrange_sets, sets_and_folders, settings_facts, tags_and_ignored_genres,
    where_to_add,
};
use sounds::TriedPhrase;

pub use commands::{ChosenHome, FolderChange, QueryCommand, SearchReach, SoundChange};

/// Runs browsing, search and labelling on a thread that owns its own
/// library, answering each command with one event.
///
/// Dropping it waits for the commands already sent: a process that ends while
/// the thread loads the text encoder crashes inside ONNX Runtime.
pub struct QueryWorker {
    commands: Option<flume::Sender<QueryCommand>>,
    thread: Option<JoinHandle<()>>,
}

impl QueryWorker {
    pub fn spawn(library: Library, events: flume::Sender<Event>) -> Self {
        Self::spawn_with(library, events, || {
            let text_encoder = TextEncoder::load()?;
            Ok(Box::new(move |text: &str| text_encoder.encode_text(text)))
        })
    }

    /// `load_text_encoder` is called once, when words are first to be compared
    /// with songs: the real one takes over a gigabyte of memory.
    pub fn spawn_with(
        library: Library,
        events: flume::Sender<Event>,
        load_text_encoder: impl Fn() -> Result<EncodeText> + Send + 'static,
    ) -> Self {
        let (commands, inbox) = flume::unbounded();
        let thread = thread::Builder::new()
            .name("curria-query".into())
            .spawn(move || {
                Answerer::new(library, Box::new(load_text_encoder)).serve(&inbox, &events)
            })
            .expect("failed to spawn the query worker");
        Self {
            commands: Some(commands),
            thread: Some(thread),
        }
    }

    pub fn send(&self, command: QueryCommand) {
        self.commands
            .as_ref()
            .expect("commands are only closed on drop")
            .send(command)
            .expect("the query worker has stopped");
    }
}

impl Drop for QueryWorker {
    fn drop(&mut self) {
        self.commands = None;
        if let Some(thread) = self.thread.take() {
            // A panic there has already been reported by the thread itself.
            let _ = thread.join();
        }
    }
}

/// Turns words into an embedding that can be compared with songs.
pub type EncodeText = Box<dyn Fn(&str) -> Result<Vec<f32>>>;

/// The query worker's state: its library, and the text encoder, loaded
/// once and kept for every search after.
struct Answerer {
    library: Library,
    load_text_encoder: Box<dyn Fn() -> Result<EncodeText>>,
    text_encoder: Option<EncodeText>,
    tried_phrase: Option<TriedPhrase>,
}

impl Answerer {
    fn new(library: Library, load_text_encoder: Box<dyn Fn() -> Result<EncodeText>>) -> Self {
        Self {
            library,
            load_text_encoder,
            text_encoder: None,
            tried_phrase: None,
        }
    }

    fn serve(mut self, inbox: &flume::Receiver<QueryCommand>, events: &flume::Sender<Event>) {
        for command in inbox.iter() {
            if events.send(self.answer(command)).is_err() {
                return;
            }
        }
    }

    fn answer(&mut self, command: QueryCommand) -> Event {
        let library = &self.library;
        match command {
            QueryCommand::ListTracks {
                request,
                label,
                order,
            } => reply(
                request,
                library.list_tracks().run(label.as_deref(), order),
                |tracks| Event::Tracks { request, tracks },
            ),
            QueryCommand::Search {
                request,
                query,
                reach,
            } => reply(request, self.search(&query, reach), |report| {
                Event::SearchResults { request, report }
            }),
            QueryCommand::PrepareSearch { request } => {
                reply(request, self.prepare_search(), |()| Event::SearchReady)
            }
            QueryCommand::FindClosest {
                request,
                description,
            } => match self.closest_songs(&description) {
                Ok(closest) => Event::ClosestSongs { request, closest },
                Err(error) => Event::Error { request, error },
            },
            QueryCommand::Suggest { request, label } => reply(
                request,
                library
                    .suggest_candidates()
                    .one_per_song(&label, SUGGESTION_LIMIT),
                |suggestions| Event::Suggestions {
                    request,
                    label,
                    suggestions,
                },
            ),
            QueryCommand::Label {
                request,
                path,
                label,
                fit,
            } => reply(
                request,
                library.label_track().run(&path, &label, fit),
                |outcome| Event::Labeled { request, outcome },
            ),
            QueryCommand::UndoRating {
                request,
                track,
                label,
            } => reply(request, library.undo_rating(track, &label), |_| {
                Event::RatingUndone {
                    request,
                    track,
                    label,
                }
            }),
            QueryCommand::ListUnrated { request } => {
                reply(request, library.list_tracks().unrated(), |songs| {
                    Event::Unrated { request, songs }
                })
            }
            QueryCommand::RateTogether {
                request,
                track,
                ratings,
            } => reply(
                request,
                library.labels().rate_together(track, &ratings),
                |()| Event::RatedTogether { request, track },
            ),
            QueryCommand::UndoRatings {
                request,
                track,
                labels,
            } => reply(
                request,
                library.labels().undo_ratings(track, &labels),
                |()| Event::RatingsUndone { request, track },
            ),
            QueryCommand::RateTracks {
                request,
                label,
                withdrawn,
                ratings,
            } => reply(
                request,
                library.labels().rate_tracks(&label, &withdrawn, &ratings),
                |()| Event::TracksRated {
                    request,
                    tracks: ratings.iter().map(|(track, _)| *track).collect(),
                },
            ),
            QueryCommand::AssessReadiness { request } => {
                reply(request, library.assess_readiness().run(), |assessment| {
                    Event::Readiness {
                        request,
                        assessment,
                        examples_needed: library.readiness_bar().min_examples,
                    }
                })
            }
            QueryCommand::ListTags { request } => reply(
                request,
                tags_and_ignored_genres(library),
                |(tags, ignored_genres)| Event::Tags {
                    request,
                    tags,
                    ignored_genres,
                },
            ),
            QueryCommand::ReadSettings { request } => {
                reply(request, settings_facts(library), |facts| {
                    Event::SettingsRead { request, facts }
                })
            }
            QueryCommand::ChooseTempo { request, song, bpm } => {
                let chosen = match bpm {
                    Some(bpm) => library.choose_tempo().set(song, bpm),
                    None => library.choose_tempo().take_back(song),
                };
                reply(request, chosen, |()| Event::TempoChosen { request })
            }
            QueryCommand::QueueBpmWrites { request, kind } => {
                reply(request, library.queue_bpm_writes().run(kind), |songs| {
                    Event::BpmWritesQueued { request, songs }
                })
            }
            QueryCommand::RequestRedo { request, redo } => {
                let recorded = match redo {
                    Redo::Analysis => library.request_analysis_again(),
                    Redo::Listening => library.request_listening_again(),
                };
                reply(request, recorded, |()| Event::RedoRequested { request })
            }
            QueryCommand::ListPlaylists { request } => {
                reply(request, library.list_home_playlists().run(), |playlists| {
                    Event::Playlists { request, playlists }
                })
            }
            QueryCommand::MarkTrainingPlaylist {
                request,
                playlist,
                label,
                existing,
            } => reply(
                request,
                library
                    .mark_training_playlist()
                    .run(&playlist, label.as_deref(), existing),
                |outcome| Event::Marked { request, outcome },
            ),
            QueryCommand::RenameTag { request, from, to } => {
                reply(request, library.rename_tag().run(&from, &to), |to| {
                    Event::TagRenamed { request, from, to }
                })
            }
            QueryCommand::ListImportReview { request } => {
                let review = library.import_review();
                let pending = review
                    .pending_playlists()
                    .and_then(|playlists| Ok((playlists, review.pending_genres()?)));
                let examples_needed = library.readiness_bar().min_examples;
                reply(request, pending, |(playlists, genres)| {
                    Event::ImportToReview {
                        request,
                        playlists,
                        genres,
                        examples_needed,
                    }
                })
            }
            QueryCommand::ApplyImportReview { request, decisions } => {
                reply(request, apply_import_review(library, &decisions), |()| {
                    Event::ImportReviewed { request }
                })
            }
            QueryCommand::UnignoreGenre { request, token } => reply(
                request,
                library
                    .ignored_genres()
                    .unignore(&token)
                    .and_then(|()| tags_and_ignored_genres(library)),
                |(tags, ignored_genres)| Event::Tags {
                    request,
                    tags,
                    ignored_genres,
                },
            ),
            QueryCommand::DeleteTag { request, tag } => {
                reply(request, library.delete_tag().run(&tag), |songs| {
                    Event::TagDeleted {
                        request,
                        tag,
                        songs,
                    }
                })
            }
            QueryCommand::UnmarkTrainingPlaylist { request, label } => reply(
                request,
                library.unmark_training_playlist().run(&label),
                |withdrawn| Event::Unmarked {
                    request,
                    label,
                    withdrawn,
                },
            ),
            QueryCommand::ReviewStanding { request } => {
                reply(request, library.standing().run(), |standing| {
                    Event::Standing { request, standing }
                })
            }
            QueryCommand::ListWaitingChanges { request } => self.waiting_changes(request),
            QueryCommand::QueueChange { request, change } => {
                match library.waiting_changes().queue(&change) {
                    Ok(_) => self.waiting_changes(request),
                    Err(error) => Event::Error { request, error },
                }
            }
            QueryCommand::DiscardChanges { request, changes } => {
                let waiting = library.waiting_changes();
                let discarded: anyhow::Result<()> = changes
                    .into_iter()
                    .try_for_each(|change| waiting.discard(change));
                match discarded {
                    Ok(()) => self.waiting_changes(request),
                    Err(error) => Event::Error { request, error },
                }
            }
            QueryCommand::ChooseHome { request, home } => reply(
                request,
                home.location()
                    .and_then(|location| library.choose_home().run(&location)),
                |report| Event::HomeChosen { request, report },
            ),
            QueryCommand::OpenLatestSet { request } => self.sets_with(request, self.latest_set()),
            QueryCommand::SendSet { request, set } => {
                reply(request, library.send_set(&set), |_| Event::SetSent {
                    request,
                    name: set.name.clone(),
                })
            }
            QueryCommand::OpenSet { request, set } => {
                self.sets_with(request, library.sets().open(set))
            }
            QueryCommand::CreateSet {
                request,
                name,
                folder,
            } => self.sets_with(request, library.create_set(&name, folder)),
            QueryCommand::ArrangeSets { request, change } => {
                let arranged =
                    arrange_sets(library, change).and_then(|()| sets_and_folders(library));
                sets_arranged(request, arranged)
            }
            QueryCommand::ListSets { request } => sets_arranged(request, sets_and_folders(library)),
            QueryCommand::AddSong {
                request,
                song,
                target,
            } => reply(request, library.add_song().run(song, &target), |added| {
                Event::SongAdded {
                    request,
                    song,
                    target,
                    added,
                }
            }),
            QueryCommand::WhereToAdd { request, song } => {
                reply(request, where_to_add(library, song), |(latest, sounds)| {
                    Event::WhereToAdd {
                        request,
                        latest,
                        sounds,
                    }
                })
            }
            QueryCommand::UndoAdd { request, added } => {
                reply(request, library.add_song().undo(&added), |is_undone| {
                    Event::AddUndone {
                        request,
                        added,
                        is_undone,
                    }
                })
            }
            QueryCommand::HideSong { request, song } => {
                reply(request, library.catalog().hide(song), |()| {
                    Event::SongHidden { request, song }
                })
            }
            QueryCommand::ShowSongAgain { request, song } => {
                reply(request, library.catalog().show_again(song), |()| {
                    Event::SongShownAgain { request }
                })
            }
            QueryCommand::RankNextSongs { request, set, key } => {
                let ranked = library.rank_next_songs(&set, key.selected, key.mode);
                reply(request, ranked, |ranked| Event::NextSongsRanked {
                    request,
                    key,
                    ranked,
                })
            }
            QueryCommand::DuplicateSet { request, set } => {
                let original = library.sets().open(set);
                let copy = original.and_then(|original| library.duplicate_set(&original));
                self.sets_with(request, copy)
            }
            QueryCommand::DeleteSet { request, set } => {
                let left = library.sets().delete(set).and_then(|()| self.latest_set());
                self.sets_with(request, left)
            }
            QueryCommand::CountSoundTags { request } => {
                reply(request, self.count_sound_tags(), |counts| {
                    Event::SoundTagCounts { request, counts }
                })
            }
            QueryCommand::SuggestSounds { request } => {
                reply(request, self.suggest_sounds(), |suggested| {
                    Event::SoundsSuggested { request, suggested }
                })
            }
            QueryCommand::FindSound { request, phrase } => {
                reply(request, self.find_sound(&phrase), |found| {
                    Event::SoundFound { request, found }
                })
            }
            QueryCommand::AdjustSound { request, term } => {
                reply(request, library.find_sound().of_saved(&term), |songs| {
                    Event::SoundFound {
                        request,
                        found: FoundSound::Songs(songs),
                    }
                })
            }
            QueryCommand::SoundSongs { request, term } => {
                reply(request, library.sound_tags().songs(&term), |songs| {
                    Event::SoundSongs { request, songs }
                })
            }
            QueryCommand::NearMisses { request, term } => reply(
                request,
                library.sound_tags().near_misses(&term, SUGGESTION_LIMIT),
                |songs| Event::NearMisses { request, songs },
            ),
            QueryCommand::ChangeSound { request, change } => {
                reply(request, self.change_sound(change), |()| {
                    Event::SoundChanged { request }
                })
            }
            QueryCommand::SongDetails { request, track } => {
                reply(request, library.song_details(track), |details| {
                    Event::SongDetails { request, details }
                })
            }
            QueryCommand::SaveSet { request, set } => {
                reply(request, library.save_set(&set), |()| Event::SetSaved {
                    request,
                })
            }
        }
    }
}

/// The text encoder, loading it on first use.
fn loaded<'a>(
    text_encoder: &'a mut Option<EncodeText>,
    load: &dyn Fn() -> Result<EncodeText>,
) -> Result<&'a EncodeText> {
    if text_encoder.is_none() {
        *text_encoder = Some(load()?);
    }
    Ok(text_encoder.as_ref().expect("text encoder was just loaded"))
}

fn sets_arranged(request: RequestId, listed: Result<(Vec<SetEntry>, Vec<SetFolder>)>) -> Event {
    reply(request, listed, |(entries, folders)| Event::SetsArranged {
        request,
        entries,
        folders,
    })
}

fn reply<T>(request: RequestId, result: Result<T>, into_event: impl FnOnce(T) -> Event) -> Event {
    match result {
        Ok(value) => into_event(value),
        Err(error) => Event::Error { request, error },
    }
}
