use crate::state::SongName;
use std::collections::HashSet;
use std::path::PathBuf;
use std::thread;

use anyhow::Result;
use curria::catalog::{Fit, TrackId};
use curria::embedding::encoder::{ClapTextEncoder, detect_device};
use curria::modeling::suggest_candidates::SUGGESTION_LIMIT;
use curria::search::{RankMode, SearchFilters};
use curria::{
    ChangeId, ExistingExamples, HomeChange, HomeLocation, HomePlaylistId, Library, SearchOutcome,
    SearchReport, TermSummary, TrackOrder,
};

use crate::state::RankingKey;
use curria::sets::{FolderId, Set, SetId};

use super::events::{Event, RequestId};
use crate::state::ImportDecisions;
use crate::state::{Redo, SettingsFacts};

/// What the set made for a user who has none is called.
const FIRST_SET: &str = "My set";

/// How many hits a search returns.
const SEARCH_LIMIT: usize = 50;

/// A fast operation for the query worker.
pub enum QueryCommand {
    ListTracks {
        request: RequestId,
        label: Option<String>,
        order: TrackOrder,
    },
    Search {
        request: RequestId,
        query: String,
        label: Option<String>,
    },
    /// The songs closest to a description, each song once.
    FindClosest {
        request: RequestId,
        description: String,
    },
    /// Different songs nobody has rated for a label, closest to its examples first.
    Suggest {
        request: RequestId,
        label: String,
    },
    Label {
        request: RequestId,
        path: String,
        label: String,
        fit: Option<u8>,
    },
    /// Take back the user's latest rating of a track's label.
    UndoRating {
        request: RequestId,
        track: TrackId,
        label: String,
    },
    ListUnrated {
        request: RequestId,
    },
    /// Rate a track for several labels, saving all of the ratings or none.
    RateTogether {
        request: RequestId,
        track: TrackId,
        ratings: Vec<(String, Fit)>,
    },
    /// Take back the user's latest rating of each of these labels.
    UndoRatings {
        request: RequestId,
        track: TrackId,
        labels: Vec<String>,
    },
    /// Rate tracks for one label, after taking back the latest rating of the
    /// `withdrawn` ones, saving all of it or none.
    RateTracks {
        request: RequestId,
        label: String,
        withdrawn: Vec<TrackId>,
        ratings: Vec<(TrackId, Fit)>,
    },
    ListTags {
        request: RequestId,
    },
    AssessReadiness {
        request: RequestId,
    },
    ListPlaylists {
        request: RequestId,
    },
    /// The library's file, its backups, and the models' size, for Settings.
    ReadSettings {
        request: RequestId,
    },
    /// Queue a BPM change for each song with a sure measured tempo.
    QueueBpmWrites {
        request: RequestId,
    },
    /// Ask the updates to measure every song again.
    RequestRedo {
        request: RequestId,
        redo: Redo,
    },
    MarkTrainingPlaylist {
        request: RequestId,
        playlist: HomePlaylistId,
        label: Option<String>,
        existing: Option<ExistingExamples>,
    },
    UnmarkTrainingPlaylist {
        request: RequestId,
        label: String,
    },
    RenameTag {
        request: RequestId,
        from: String,
        to: String,
    },
    DeleteTag {
        request: RequestId,
        tag: String,
    },
    UnignoreGenre {
        request: RequestId,
        token: String,
    },
    ReviewStanding {
        request: RequestId,
    },
    /// The playlists and genre tokens nobody has reviewed yet.
    ListImportReview {
        request: RequestId,
    },
    /// Apply what the user decided in the import review.
    ApplyImportReview {
        request: RequestId,
        decisions: ImportDecisions,
    },
    ListWaitingChanges {
        request: RequestId,
    },
    /// Keep a change to the home until the user approves it.
    QueueChange {
        request: RequestId,
        change: HomeChange,
    },
    DiscardChanges {
        request: RequestId,
        changes: Vec<ChangeId>,
    },
    ChooseHome {
        request: RequestId,
        home: ChosenHome,
    },
    /// The set the user built last, or a new one when there is none.
    OpenLatestSet {
        request: RequestId,
    },
    /// Queue the set as a new home playlist, waiting for approval.
    SendSet {
        request: RequestId,
        set: Set,
    },
    OpenSet {
        request: RequestId,
        set: SetId,
    },
    /// Start a set in a folder, or outside any, and open it.
    CreateSet {
        request: RequestId,
        name: String,
        folder: Option<FolderId>,
    },
    ArrangeSets {
        request: RequestId,
        change: FolderChange,
    },
    /// Delete a set and open the latest one left, or a new one.
    DeleteSet {
        request: RequestId,
        set: SetId,
    },
    /// Rank the songs not in a set by how well they follow one in it.
    RankNextSongs {
        request: RequestId,
        set: Set,
        key: RankingKey,
    },
    /// Copy a set and open the copy.
    DuplicateSet {
        request: RequestId,
        set: SetId,
    },
    /// Store the set as it now is.
    SaveSet {
        request: RequestId,
        set: Set,
    },
    /// Vocabulary terms containing `filter`, with song counts.
    SoundTerms {
        request: RequestId,
        filter: String,
    },
    SoundSongs {
        request: RequestId,
        term: String,
    },
    ChangeSound {
        request: RequestId,
        change: SoundChange,
    },
    /// When a song was added, its sound tags and its places in sets.
    SongDetails {
        request: RequestId,
        track: TrackId,
    },
}

/// What the user does to the folders sets are kept in.
#[derive(Debug, Clone, PartialEq)]
pub enum FolderChange {
    Create {
        name: String,
        parent: Option<FolderId>,
    },
    Rename {
        folder: FolderId,
        name: String,
    },
    Expand {
        folder: FolderId,
        is_expanded: bool,
    },
    MoveFolder {
        folder: FolderId,
        into: Option<FolderId>,
    },
    MoveSet {
        set: SetId,
        into: Option<FolderId>,
    },
    Delete {
        folder: FolderId,
    },
}

/// What the user does to a sound tag.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundChange {
    Save {
        term: String,
    },
    Remove {
        term: String,
    },
    Switch {
        term: String,
        track: TrackId,
        is_on: bool,
    },
}

/// The music library the user picked to keep curria in step with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChosenHome {
    InstalledRekordbox,
    InstalledTraktor,
    AppleMusic,
    Folders {
        music_dir: PathBuf,
        playlist_dir: PathBuf,
    },
}

impl ChosenHome {
    fn location(self) -> Result<HomeLocation> {
        match self {
            Self::InstalledRekordbox => HomeLocation::installed_rekordbox(),
            Self::InstalledTraktor => HomeLocation::installed_traktor(),
            Self::AppleMusic => HomeLocation::apple_music(),
            Self::Folders {
                music_dir,
                playlist_dir,
            } => Ok(HomeLocation::PlaylistFiles {
                music_dir,
                playlist_dir,
            }),
        }
    }
}

/// Runs browsing, search and labelling on a thread that owns its own
/// library, answering each command with one event.
pub struct QueryWorker {
    commands: flume::Sender<QueryCommand>,
}

impl QueryWorker {
    pub fn spawn(library: Library, events: flume::Sender<Event>) -> Self {
        let (commands, inbox) = flume::unbounded();
        thread::Builder::new()
            .name("curria-query".into())
            .spawn(move || Answerer::new(library).serve(&inbox, &events))
            .expect("failed to spawn the query worker");
        Self { commands }
    }

    pub fn send(&self, command: QueryCommand) {
        self.commands
            .send(command)
            .expect("the query worker has stopped");
    }
}

/// The query worker's state: its library, and the text encoder loaded by
/// the first search and kept for every search after.
struct Answerer {
    library: Library,
    text_encoder: Option<ClapTextEncoder>,
}

impl Answerer {
    fn new(library: Library) -> Self {
        Self {
            library,
            text_encoder: None,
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
                label,
            } => reply(request, self.search(&query, label), |report| {
                Event::SearchResults { request, report }
            }),
            QueryCommand::FindClosest {
                request,
                description,
            } => match self.closest_songs(&description) {
                Ok(songs) => Event::ClosestSongs {
                    request,
                    searchable: songs.is_some(),
                    songs: songs.unwrap_or_default(),
                },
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
                library.catalog().rate_together(track, &ratings),
                |()| Event::RatedTogether { request, track },
            ),
            QueryCommand::UndoRatings {
                request,
                track,
                labels,
            } => reply(
                request,
                library.catalog().undo_ratings(track, &labels),
                |()| Event::RatingsUndone { request, track },
            ),
            QueryCommand::RateTracks {
                request,
                label,
                withdrawn,
                ratings,
            } => reply(
                request,
                library.catalog().rate_tracks(&label, &withdrawn, &ratings),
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
            QueryCommand::QueueBpmWrites { request } => {
                reply(request, library.queue_bpm_writes().run(), |songs| {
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
                let arranged = arrange_sets(library, change)
                    .and_then(|()| Ok((library.sets().list()?, library.set_folders().list()?)));
                reply(request, arranged, |(entries, folders)| {
                    Event::SetsArranged {
                        request,
                        entries,
                        folders,
                    }
                })
            }
            QueryCommand::RankNextSongs { request, set, key } => {
                let ranked = library.rank_next_songs(&set, key.selected, key.mode());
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
            QueryCommand::SoundTerms { request, filter } => {
                reply(request, self.sound_terms(&filter), |terms| {
                    Event::SoundTerms { request, terms }
                })
            }
            QueryCommand::SoundSongs { request, term } => {
                reply(request, library.sound_tags().songs(&term), |songs| {
                    Event::SoundSongs { request, songs }
                })
            }
            QueryCommand::ChangeSound { request, change } => {
                reply(request, change_sound(library, change), |()| {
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

    /// The set now open, with every set to choose from.
    fn sets_with(&self, request: RequestId, open: Result<Set>) -> Event {
        let listed = open.and_then(|set| {
            let names = self.song_names(&set)?;
            let folders = self.library.set_folders().list()?;
            Ok((self.library.sets().list()?, folders, set, names))
        });
        reply(request, listed, |(entries, folders, set, names)| Event::SetOpened {
            request,
            entries,
            folders,
            set,
            names,
        })
    }

    fn song_names(&self, set: &Set) -> Result<Vec<SongName>> {
        let catalog = self.library.catalog();
        let mut names = Vec::new();
        for id in set.songs() {
            if let Some(track) = catalog.track(id)? {
                names.push(SongName::of(&track));
            }
        }
        Ok(names)
    }

    /// Terms are encoded once, the first time the screen is opened.
    fn sound_terms(&mut self, filter: &str) -> Result<Vec<TermSummary>> {
        let sound_tags = self.library.sound_tags();
        if sound_tags.needs_term_embeddings()? {
            let text_encoder = loaded(&mut self.text_encoder)?;
            sound_tags.cache_term_embeddings(&|text| text_encoder.encode_text(text))?;
        }
        sound_tags.terms(filter)
    }

    fn latest_set(&self) -> Result<Set> {
        let sets = self.library.sets();
        match sets.list()?.last() {
            Some(entry) => sets.open(entry.id),
            None => self.library.create_set(FIRST_SET, None),
        }
    }

    fn waiting_changes(&self, request: RequestId) -> Event {
        let listed = self.library.waiting_changes().list().and_then(|changes| {
            let blocked_by = self.library.approve_changes().blocked_by()?;
            Ok((changes, blocked_by))
        });
        reply(request, listed, |(changes, blocked_by)| {
            Event::WaitingChanges {
                request,
                changes,
                blocked_by,
            }
        })
    }

    /// `None` when no song can be searched yet. Copies of one song are listed
    /// once, as the closest copy.
    fn closest_songs(&mut self, description: &str) -> Result<Option<Vec<TrackId>>> {
        let report = self.search(description, None)?;
        let SearchOutcome::Ranked(hits) = report.outcome else {
            return Ok(None);
        };
        let songs = self.library.catalog().song_keys()?;
        let mut listed = HashSet::new();
        Ok(Some(
            hits.iter()
                .map(|hit| hit.result.track.id())
                .filter(|id| songs.get(id).is_none_or(|song| listed.insert(song.clone())))
                .collect(),
        ))
    }

    fn search(&mut self, query: &str, label: Option<String>) -> Result<SearchReport> {
        let filters = SearchFilters {
            label,
            ..SearchFilters::default()
        };
        let text_encoder = loaded(&mut self.text_encoder)?;
        self.library.search().run_with_encoder(
            text_encoder,
            query,
            SEARCH_LIMIT,
            &filters,
            RankMode::MeanPool,
        )
    }
}

/// The text encoder, loading it on first use.
fn loaded(text_encoder: &mut Option<ClapTextEncoder>) -> Result<&ClapTextEncoder> {
    if text_encoder.is_none() {
        *text_encoder = Some(ClapTextEncoder::new(&detect_device()?)?);
    }
    Ok(text_encoder.as_ref().expect("text encoder was just loaded"))
}

fn arrange_sets(library: &Library, change: FolderChange) -> Result<()> {
    let folders = library.set_folders();
    match change {
        FolderChange::Create { name, parent } => folders.create(&name, parent).map(drop),
        FolderChange::Rename { folder, name } => folders.rename(folder, &name),
        FolderChange::Expand {
            folder,
            is_expanded,
        } => folders.expand(folder, is_expanded),
        FolderChange::MoveFolder { folder, into } => folders.move_folder(folder, into),
        FolderChange::MoveSet { set, into } => folders.move_set(set, into),
        FolderChange::Delete { folder } => library.delete_set_folder(folder),
    }
}

fn change_sound(library: &Library, change: SoundChange) -> Result<()> {
    let sound_tags = library.sound_tags();
    match change {
        SoundChange::Save { term } => sound_tags.save(&term).map(drop),
        SoundChange::Remove { term } => sound_tags.remove(&term).map(drop),
        SoundChange::Switch { term, track, is_on } => {
            sound_tags.switch(&term, track, is_on).map(drop)
        }
    }
}

fn reply<T>(request: RequestId, result: Result<T>, into_event: impl FnOnce(T) -> Event) -> Event {
    match result {
        Ok(value) => into_event(value),
        Err(error) => Event::Error { request, error },
    }
}

fn settings_facts(library: &Library) -> Result<SettingsFacts> {
    let files = library.files()?;
    Ok(SettingsFacts {
        library_path: files.path().to_path_buf(),
        library_bytes: files.size_bytes(),
        backups: files.backups().list()?,
        model_bytes: curria::model_files_size()?,
        bpm_offer: library.queue_bpm_writes().offer()?,
    })
}

fn tags_and_ignored_genres(library: &Library) -> anyhow::Result<(Vec<String>, Vec<String>)> {
    Ok((
        library.catalog().labels_in_creation_order()?,
        library.ignored_genres().all()?,
    ))
}

fn apply_import_review(library: &Library, decisions: &ImportDecisions) -> Result<()> {
    let review = library.import_review();
    for (playlist, choice) in &decisions.playlists {
        review.choose_playlist(playlist, *choice)?;
    }
    for (token, makes_a_tag) in &decisions.genres {
        if *makes_a_tag {
            review.make_genre_tag(token)?;
        } else {
            review.ignore_genre(token)?;
        }
    }
    Ok(())
}
