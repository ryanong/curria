//! The answers that take more than one call to the library.

use std::collections::HashSet;

use anyhow::Result;
use curria::catalog::TrackId;
use curria::embedding::encoder::{ClapTextEncoder, detect_device};
use curria::search::{RankMode, SearchFilters};
use curria::sets::{Set, SetEntry, SetFolder};
use curria::{Library, SearchOutcome, SearchReport, TermSummary, UsedLatest};

use super::{Answerer, FolderChange, SearchReach, SoundChange, reply};
use crate::state::{ImportDecisions, SettingsFacts, SongName};
use crate::workers::events::{Event, RequestId};

/// What the set made for a user who has none is called.
const FIRST_SET: &str = "My set";

/// How many hits a search for the closest songs returns.
const CLOSEST_LIMIT: usize = 50;

/// The user's tags and sets, latest first, and the sound tags `song` has.
pub(super) fn where_to_add(library: &Library, song: TrackId) -> Result<(UsedLatest, Vec<String>)> {
    let sounds = library.sound_tags().of_song(song)?;
    let has = sounds.into_iter().filter(|sound| sound.has_sound);
    Ok((
        library.used_latest()?,
        has.map(|sound| sound.term).collect(),
    ))
}

impl Answerer {
    /// The set now open, with every set to choose from.
    pub(super) fn sets_with(&self, request: RequestId, open: Result<Set>) -> Event {
        let listed = open.and_then(|set| {
            let names = self.song_names(&set)?;
            let folders = self.library.set_folders().list()?;
            Ok((self.library.sets().list()?, folders, set, names))
        });
        reply(request, listed, |(entries, folders, set, names)| {
            Event::SetOpened {
                request,
                entries,
                folders,
                set,
                names,
            }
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
    pub(super) fn sound_terms(&mut self, filter: &str) -> Result<Vec<TermSummary>> {
        let sound_tags = self.library.sound_tags();
        if sound_tags.needs_term_embeddings()? {
            let text_encoder = loaded(&mut self.text_encoder)?;
            sound_tags.cache_term_embeddings(&|text| text_encoder.encode_text(text))?;
        }
        sound_tags.terms(filter)
    }

    pub(super) fn latest_set(&self) -> Result<Set> {
        let sets = self.library.sets();
        match sets.list()?.last() {
            Some(entry) => sets.open(entry.id),
            None => self.library.create_set(FIRST_SET, None),
        }
    }

    pub(super) fn waiting_changes(&self, request: RequestId) -> Event {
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
    pub(super) fn closest_songs(&mut self, description: &str) -> Result<Option<Vec<TrackId>>> {
        let report = self.search(description, None, SearchReach::Closest)?;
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

    pub(super) fn prepare_search(&mut self) -> Result<()> {
        loaded(&mut self.text_encoder).map(|_| ())
    }

    pub(super) fn search(
        &mut self,
        query: &str,
        label: Option<String>,
        reach: SearchReach,
    ) -> Result<SearchReport> {
        let limit = match reach {
            SearchReach::Closest => CLOSEST_LIMIT,
            SearchReach::EverySong => usize::MAX,
        };
        let filters = SearchFilters {
            label,
            ..SearchFilters::default()
        };
        let text_encoder = loaded(&mut self.text_encoder)?;
        self.library.search().run_with_encoder(
            text_encoder,
            query,
            limit,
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

pub(super) fn arrange_sets(library: &Library, change: FolderChange) -> Result<()> {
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

pub(super) fn sets_and_folders(library: &Library) -> Result<(Vec<SetEntry>, Vec<SetFolder>)> {
    Ok((library.sets().list()?, library.set_folders().list()?))
}

pub(super) fn change_sound(library: &Library, change: SoundChange) -> Result<()> {
    let sound_tags = library.sound_tags();
    match change {
        SoundChange::Save { term } => sound_tags.save(&term).map(drop),
        SoundChange::Remove { term } => sound_tags.remove(&term).map(drop),
        SoundChange::Switch { term, track, is_on } => {
            sound_tags.switch(&term, track, is_on).map(drop)
        }
        SoundChange::ClearSwitch { term, track } => sound_tags.clear_switch(&term, track).map(drop),
    }
}

pub(super) fn settings_facts(library: &Library) -> Result<SettingsFacts> {
    let files = library.files()?;
    Ok(SettingsFacts {
        library_path: files.path().to_path_buf(),
        library_bytes: files.size_bytes(),
        backups: files.backups().list()?,
        model_bytes: curria::model_files_size()?,
        bpm_offer: library.queue_bpm_writes().offer()?,
    })
}

pub(super) fn tags_and_ignored_genres(
    library: &Library,
) -> anyhow::Result<(Vec<String>, Vec<String>)> {
    Ok((
        library.labels().labels_in_creation_order()?,
        library.ignored_genres().all()?,
    ))
}

pub(super) fn apply_import_review(library: &Library, decisions: &ImportDecisions) -> Result<()> {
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
