//! The Sources screen: one update, changes that wait, and playlists that teach.

use std::path::PathBuf;

use curria::{
    ChangeId, ChooseHomeReport, ExistingExamples, HomeLocation, HomePlaylistEntry, LibraryStanding,
    LibraryUpdateReport, MarkOutcome, UnreadableReason, UnreadableSong, WatchedFolder,
};

use super::approvals::{Approvals, describe_approval};
use super::counts::songs;
use super::teaching_playlists::{NewTeacher, Teacher, TeacherChange};
use super::update_steps::{Running, StepRow, Unfinished, headline, step_rows};
use super::{Area, LibraryState, Notice, RunningJob};
use crate::workers::{ChosenHome, JobKind, JobReport, QueryCommand, RequestId};

#[derive(Default)]
pub struct Sources {
    request: Option<RequestId>,
    standing: Option<LibraryStanding>,
    /// How the last update ended, if it did not finish.
    unfinished: Option<Unfinished>,
    /// What went wrong with single songs in the last update.
    warnings: Vec<String>,
    /// Songs the last update could not read.
    unreadable: Vec<UnreadableSong>,
    /// The library was chosen at first launch: review it once it is read.
    review_after_update: bool,
    approvals: Approvals,
    teacher_change: TeacherChange,
    folders: HomeFolders,
    /// The user asked to change the home they have.
    changing_home: bool,
}

/// The folders the user has picked so far for a home made of playlist files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HomeFolders {
    pub music: Option<PathBuf>,
    pub playlists: Option<PathBuf>,
}

impl Sources {
    pub fn standing(&self) -> Option<&LibraryStanding> {
        self.standing.as_ref()
    }

    /// Whether the library is known to have no home.
    /// Whether the choice of home shows: there is none, or the user asked
    /// to change it.
    pub fn is_choosing_home(&self) -> bool {
        self.needs_home() || self.changing_home
    }

    pub fn is_changing_home(&self) -> bool {
        self.changing_home
    }

    pub fn needs_home(&self) -> bool {
        self.standing
            .as_ref()
            .is_some_and(|standing| standing.home.is_none())
    }

    /// No songs and no music library yet: the user is just starting.
    pub fn is_first_launch(&self) -> bool {
        self.needs_home()
            && self
                .standing
                .as_ref()
                .is_some_and(|standing| standing.songs == 0)
    }

    /// How many songs the home holds, and when curria last read it.
    pub fn home_summary(&self) -> Option<String> {
        let standing = self.standing.as_ref()?;
        standing.home.as_ref()?;
        let read = match &standing.home_read_on {
            Some(day) => format!("read {day}"),
            None => "not read yet".to_string(),
        };
        Some(format!("{} · {read}", songs(standing.songs)))
    }

    /// What the user calls the app or folder their music library is in.
    pub fn home_name(&self) -> Option<&'static str> {
        Some(match self.standing.as_ref()?.home.as_ref()? {
            HomeLocation::Rekordbox { .. } => "Rekordbox",
            HomeLocation::Traktor { .. } => "Traktor",
            HomeLocation::AppleMusic { .. } => "Apple Music",
            HomeLocation::PlaylistFiles { .. } => "Your folder of playlists",
        })
    }

    /// Where the home is on this computer, with `~` for the home folder.
    pub fn home_location(&self) -> Option<String> {
        let path = match self.standing.as_ref()?.home.as_ref()? {
            HomeLocation::Rekordbox { master_db, .. } => master_db.parent()?.to_path_buf(),
            HomeLocation::Traktor { collection_nml, .. } => collection_nml.clone(),
            HomeLocation::PlaylistFiles { music_dir, .. } => music_dir.clone(),
            HomeLocation::AppleMusic { .. } => return Some("Music on this Mac".into()),
        };
        Some(tilde(&path.to_string_lossy()))
    }

    pub fn watched_folders(&self) -> &[WatchedFolder] {
        self.standing
            .as_ref()
            .map_or(&[], |standing| standing.watched_folders.as_slice())
    }

    /// The side panel shows the update while it runs or changes wait for
    /// an OK, and the home library's details otherwise.
    pub fn shows_update(&self, job: Option<&RunningJob>) -> bool {
        running(job).is_some() || !self.approvals.rows().is_empty() || self.unfinished.is_some()
    }

    pub fn approvals(&self) -> &Approvals {
        &self.approvals
    }

    pub fn teacher_change(&self) -> &TeacherChange {
        &self.teacher_change
    }

    pub fn folders(&self) -> &HomeFolders {
        &self.folders
    }

    /// Why the last update failed.
    pub fn failure(&self) -> Option<&str> {
        self.unfinished.as_ref()?.failure.as_deref()
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Each song the last update could not read, with why.
    pub fn unreadable(&self) -> Vec<String> {
        let home = self.home_name();
        self.unreadable
            .iter()
            .map(|song| describe_unreadable(song, home))
            .collect()
    }

    pub fn headline(&self, job: Option<&RunningJob>) -> String {
        match &self.standing {
            Some(standing) => headline(standing, running(job), self.unfinished.as_ref()),
            None => "Looking at your library…".into(),
        }
    }

    pub fn steps(&self, job: Option<&RunningJob>) -> Vec<StepRow> {
        self.standing
            .as_ref()
            .map(|standing| step_rows(standing, running(job), self.unfinished.as_ref()))
            .unwrap_or_default()
    }
}

/// `path` with the user's home folder written `~`.
pub fn tilde(path: &str) -> String {
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && path.starts_with(&home) => {
            format!("~{}", &path[home.len()..])
        }
        _ => path.to_string(),
    }
}

fn running(job: Option<&RunningJob>) -> Option<Running> {
    job.filter(|job| job.kind == JobKind::Update)
        .map(|job| Running {
            step: job.step,
            fraction: job.fraction(),
        })
}

impl LibraryState {
    pub fn sources(&self) -> &Sources {
        &self.sources
    }

    pub fn refresh_sources(&mut self) {
        let request = self.take_request_id();
        self.sources.request = Some(request);
        self.queries.send(QueryCommand::ReviewStanding { request });
        let request = self.take_request_id();
        self.sources.approvals.awaiting(request);
        self.queries
            .send(QueryCommand::ListWaitingChanges { request });
    }

    // ── Updating ────────────────────────────────────────────────────────

    pub fn update_library(&mut self) {
        if self.running_job.is_some() {
            return;
        }
        self.sources.unfinished = None;
        self.sources.warnings.clear();
        self.start_job(JobKind::Update);
    }

    // ── The home ────────────────────────────────────────────────────────

    pub fn choose_rekordbox(&mut self) {
        self.choose_home(ChosenHome::InstalledRekordbox);
    }

    pub fn choose_traktor(&mut self) {
        self.choose_home(ChosenHome::InstalledTraktor);
    }

    pub fn choose_apple_music(&mut self) {
        self.choose_home(ChosenHome::AppleMusic);
    }

    pub fn pick_music_folder(&mut self, folder: PathBuf) {
        self.sources.folders.music = Some(folder);
    }

    pub fn pick_playlist_folder(&mut self, folder: PathBuf) {
        self.sources.folders.playlists = Some(folder);
    }

    /// Use the picked folders as the home, once both are picked.
    pub fn choose_folders(&mut self) {
        let HomeFolders { music, playlists } = self.sources.folders.clone();
        if let (Some(music_dir), Some(playlist_dir)) = (music, playlists) {
            self.choose_home(ChosenHome::Folders {
                music_dir,
                playlist_dir,
            });
        }
    }

    pub fn start_changing_home(&mut self) {
        self.sources.changing_home = true;
    }

    pub fn stop_changing_home(&mut self) {
        self.sources.changing_home = false;
    }

    // ── Watched folders ─────────────────────────────────────────────────

    pub fn watch_folder(&mut self, path: PathBuf) {
        let request = self.take_request_id();
        self.queries
            .send(QueryCommand::WatchFolder { request, path });
    }

    pub fn unwatch_folder(&mut self, path: String) {
        let request = self.take_request_id();
        self.queries
            .send(QueryCommand::UnwatchFolder { request, path });
    }

    /// Read a folder as soon as it is watched.
    pub(super) fn folder_watched(&mut self) {
        self.refresh_sources();
        self.update_library();
    }

    fn choose_home(&mut self, home: ChosenHome) {
        let request = self.take_request_id();
        self.queries
            .send(QueryCommand::ChooseHome { request, home });
    }

    // ── Waiting changes ─────────────────────────────────────────────────

    pub fn flip_change(&mut self, change: ChangeId) {
        self.sources.approvals.flip(change);
    }

    /// Skip a row of waiting changes: they leave the list, unwritten.
    pub fn skip_changes(&mut self, changes: Vec<ChangeId>) {
        let request = self.take_request_id();
        self.sources.approvals.awaiting(request);
        self.queries
            .send(QueryCommand::DiscardChanges { request, changes });
    }

    pub fn can_approve(&self) -> bool {
        self.running_job.is_none() && !self.sources.approvals.ticked().is_empty()
    }

    /// Write the ticked changes to the home.
    pub fn approve_changes(&mut self) {
        if !self.can_approve() {
            return;
        }
        let ticked = self.sources.approvals.ticked();
        self.sources.approvals.acted_on();
        self.start_job(JobKind::Approve(ticked));
    }

    // ── Playlists that teach ────────────────────────────────────────────

    pub fn teachers(&self) -> Vec<Teacher> {
        let Some(standing) = &self.sources.standing else {
            return Vec::new();
        };
        standing
            .training_playlists
            .iter()
            .map(|training| Teacher::of(training, self.playlists.find(&training.playlist)))
            .collect()
    }

    /// Tags that no playlist teaches yet.
    pub fn tags_without_teacher(&self) -> Vec<String> {
        let taught: Vec<_> = self.teachers().into_iter().map(|it| it.tag).collect();
        self.tag_colours
            .names()
            .iter()
            .filter(|tag| !taught.contains(tag))
            .cloned()
            .collect()
    }

    pub fn start_adding_teacher(&mut self) {
        self.sources.teacher_change = TeacherChange::Adding(NewTeacher::default());
        self.refresh_playlists();
    }

    pub fn start_removing_teacher(&mut self, tag: String) {
        self.sources.teacher_change = TeacherChange::Removing(tag);
    }

    pub fn leave_teachers_alone(&mut self) {
        self.sources.teacher_change = TeacherChange::None;
    }

    pub fn choose_teaching_playlist(&mut self, playlist: HomePlaylistEntry) {
        self.change_new_teacher(|teacher| teacher.playlist = Some(playlist));
    }

    pub fn choose_tag_to_teach(&mut self, tag: Option<String>) {
        self.change_new_teacher(|teacher| teacher.tag = tag);
    }

    /// Let the chosen playlist teach the chosen tag. Asks first when the tag
    /// has songs outside the playlist.
    pub fn add_teacher(&mut self) {
        self.mark_chosen_playlist(None);
    }

    pub fn add_teacher_and(&mut self, songs_outside: ExistingExamples) {
        self.mark_chosen_playlist(Some(songs_outside));
    }

    fn mark_chosen_playlist(&mut self, existing: Option<ExistingExamples>) {
        let request = self.take_request_id();
        let TeacherChange::Adding(teacher) = &mut self.sources.teacher_change else {
            return;
        };
        if !teacher.can_be_added() {
            return;
        }
        let Some(playlist) = teacher.playlist.as_ref().map(|entry| entry.id.clone()) else {
            return;
        };
        teacher.sent(request);
        let label = teacher.tag.clone();
        self.queries.send(QueryCommand::MarkTrainingPlaylist {
            request,
            playlist,
            label,
            existing,
        });
    }

    pub fn remove_teacher(&mut self) {
        let TeacherChange::Removing(label) = std::mem::take(&mut self.sources.teacher_change)
        else {
            return;
        };
        let request = self.take_request_id();
        self.queries
            .send(QueryCommand::UnmarkTrainingPlaylist { request, label });
    }

    fn change_new_teacher(&mut self, change: impl FnOnce(&mut NewTeacher)) {
        if let TeacherChange::Adding(teacher) = &mut self.sources.teacher_change
            && !teacher.is_being_added()
        {
            teacher.outside = None;
            change(teacher);
        }
    }

    // ── Events ──────────────────────────────────────────────────────────

    pub(super) fn standing_reviewed(&mut self, request: RequestId, standing: LibraryStanding) {
        if self.sources.request == Some(request) {
            self.sources.standing = Some(standing);
        }
    }

    pub(super) fn changes_listed(
        &mut self,
        request: RequestId,
        changes: Vec<curria::WaitingChange>,
        blocked_by: Option<String>,
    ) {
        self.sources.approvals.receive(request, changes, blocked_by);
    }

    pub(super) fn home_chosen(&mut self, report: &ChooseHomeReport) {
        let first_launch = self.sources.is_first_launch();
        self.sources.folders = HomeFolders::default();
        self.sources.changing_home = false;
        if first_launch {
            self.read_first_home();
            return;
        }
        let mut message = "Your music library is chosen. Update now to read it.".to_string();
        if !report.unlinked_labels.is_empty() {
            message.push_str(&format!(
                " Playlists from the one before no longer teach {}.",
                report.unlinked_labels.join(", ")
            ));
        }
        self.inform(message);
        self.refresh_playlists();
        self.refresh_sources();
    }

    /// Read the music library chosen at first launch straight away.
    fn read_first_home(&mut self) {
        self.inform("Reading your music library…".to_string());
        self.sources.review_after_update = true;
        self.refresh_playlists();
        self.refresh_sources();
        self.update_library();
    }

    /// Bring music in from a folder: the folders are chosen on Sources.
    pub fn bring_in_a_folder(&mut self) {
        self.navigation.open(Area::Sources);
    }

    pub(super) fn teacher_marked(&mut self, outcome: MarkOutcome) {
        match outcome {
            MarkOutcome::Linked { label } => {
                self.sources.teacher_change = TeacherChange::None;
                self.inform(format!("The playlist teaches {label}"));
                self.sync_is_wanted = true;
                self.sync_if_wanted();
                self.refresh_after_catalog_change();
                self.refresh_sources();
            }
            MarkOutcome::NeedsDecision { label, outside } => {
                if let TeacherChange::Adding(teacher) = &mut self.sources.teacher_change {
                    teacher.needs_decision(label, outside.len());
                }
            }
        }
    }

    pub(super) fn adding_teacher_failed(&mut self, request: RequestId) {
        if let TeacherChange::Adding(teacher) = &mut self.sources.teacher_change
            && teacher.owns(request)
        {
            teacher.failed();
        }
    }

    pub(super) fn job_reported(&mut self, report: &JobReport) {
        match report {
            JobReport::Updated(update) => {
                self.sources.unreadable = update.unreadable.clone();
                self.inform(describe_update(update));
                if std::mem::take(&mut self.sources.review_after_update) {
                    self.open_import_review();
                }
            }
            JobReport::Synced(_) => self.learn_from_changed_playlists(report),
            JobReport::Approved(approval) => self.notices.extend(describe_approval(approval)),
            JobReport::BackedUp(_)
            | JobReport::Restored { .. }
            | JobReport::LibraryDeleted { .. }
            | JobReport::ModelsDeleted => self.upkeep_reported(report),
        }
    }

    /// Remember where an update ended early, and say why a job failed wherever
    /// the user is now.
    pub(super) fn job_ended_early(&mut self, failure: Option<String>) {
        let Some(job) = &self.running_job else {
            return;
        };
        if job.kind == JobKind::Update {
            self.sources.unfinished = Some(Unfinished {
                step: job.step,
                failure: failure.clone(),
            });
        }
        if let Some(reason) = failure {
            self.notices.push(Notice::Error(reason));
        }
    }

    pub(super) fn keep_warnings(&mut self) {
        if let Some(job) = &mut self.running_job
            && job.kind == JobKind::Update
        {
            self.sources.warnings = std::mem::take(&mut job.warnings);
        }
    }
}

/// Why `song` could not be read, in words that fit the `home` it came from.
fn describe_unreadable(song: &UnreadableSong, home: Option<&str>) -> String {
    let why = match &song.reason {
        UnreadableReason::Missing => "file missing".to_string(),
        UnreadableReason::NotOnThisComputer if home == Some("Apple Music") => {
            "in iCloud only: download it in Music to include it".to_string()
        }
        UnreadableReason::NotOnThisComputer => "not on this computer".to_string(),
        UnreadableReason::Protected => "copy-protected, so it cannot be heard".to_string(),
        UnreadableReason::Damaged(reason) => format!("damaged: {reason}"),
    };
    format!("{} ({why})", song.name)
}

/// What an update did, or that there was nothing to do.
fn describe_update(report: &LibraryUpdateReport) -> String {
    let added = report.read.as_ref().map_or(0, |read| read.added);
    let heard = report.listened.map_or(0, |listened| listened.heard);
    let suggested: usize = report
        .suggested
        .iter()
        .flat_map(|suggested| suggested.label_counts.values())
        .sum();
    let done: Vec<String> = [
        (added > 0).then(|| format!("found {}", new_songs(added))),
        (heard > 0).then(|| format!("listened to {}", songs(heard))),
        report
            .learned
            .as_ref()
            .map(|learned| format!("learned from {} you tagged", songs(learned.trained_on))),
        (suggested > 0).then(|| format!("suggested {suggested} tags")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if done.is_empty() {
        "Everything is up to date".into()
    } else {
        format!("Curria {}", done.join(", "))
    }
}

fn new_songs(count: usize) -> String {
    super::counts::counted(count, "new song")
}

#[cfg(test)]
mod tests {
    use super::*;
    use curria::{ListenReport, SyncReport};

    #[test]
    fn an_unreadable_song_is_named_with_why() {
        let missing = UnreadableSong {
            name: "Kora Dawn.m4a".into(),
            reason: UnreadableReason::Missing,
        };
        let damaged = UnreadableSong {
            name: "Low Tide.flac".into(),
            reason: UnreadableReason::Damaged("no audio in it".into()),
        };

        assert_eq!(
            describe_unreadable(&missing, None),
            "Kora Dawn.m4a (file missing)"
        );
        assert_eq!(
            describe_unreadable(&damaged, None),
            "Low Tide.flac (damaged: no audio in it)"
        );
    }

    #[test]
    fn the_home_is_summed_up_by_its_songs_and_when_it_was_read() {
        let sources = Sources {
            standing: Some(LibraryStanding {
                home: Some(HomeLocation::apple_music().unwrap()),
                songs: 1011,
                home_read_on: Some("2026-12-20".into()),
                ..LibraryStanding::default()
            }),
            ..Sources::default()
        };

        assert_eq!(
            sources.home_summary().as_deref(),
            Some("1,011 songs · read 2026-12-20")
        );
    }

    #[test]
    fn a_protected_song_says_it_is_copy_protected() {
        let song = UnreadableSong {
            name: "Old Purchase.m4p".into(),
            reason: UnreadableReason::Protected,
        };

        assert_eq!(
            describe_unreadable(&song, Some("Rekordbox")),
            "Old Purchase.m4p (copy-protected, so it cannot be heard)"
        );
    }

    #[test]
    fn an_apple_music_song_in_icloud_says_to_download_it() {
        let song = UnreadableSong {
            name: "Kora Dawn – Ama (Music)".into(),
            reason: UnreadableReason::NotOnThisComputer,
        };

        assert_eq!(
            describe_unreadable(&song, Some("Apple Music")),
            "Kora Dawn – Ama (Music) (in iCloud only: download it in Music to include it)"
        );
    }

    #[test]
    fn an_update_that_did_nothing_says_everything_is_up_to_date() {
        let report = LibraryUpdateReport {
            read: Some(SyncReport {
                updated: 1011,
                ..SyncReport::default()
            }),
            ..LibraryUpdateReport::default()
        };

        assert_eq!(describe_update(&report), "Everything is up to date");
    }

    #[test]
    fn an_update_says_what_it_did() {
        let report = LibraryUpdateReport {
            read: Some(SyncReport {
                added: 12,
                ..SyncReport::default()
            }),
            listened: Some(ListenReport {
                heard: 12,
                remaining: 0,
            }),
            ..LibraryUpdateReport::default()
        };

        assert_eq!(
            describe_update(&report),
            "Curria found 12 new songs, listened to 12 songs"
        );
    }
}
