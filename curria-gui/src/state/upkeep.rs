//! What the Settings screen does: saving preferences, backing up, restoring
//! and deleting the library, and deleting the models.

use std::path::PathBuf;

use curria::backups::Backup;
use curria::infra::config::{KeyNotation, Volume};
use curria::infra::config_file::ConfigFile;
use curria::infra::readiness_setting::ReadinessSetting;
use curria::song_tempo::BpmKind;

use super::counts::counted;
use super::settings::{Confirming, Redo, Settings, SettingsFacts};
use super::{Area, Learning, LibraryState, job_name};
use crate::playback::OutputInUse;
use crate::workers::{JobKind, JobReport, PlaybackCommand, QueryCommand, RequestId};

impl LibraryState {
    /// Keep preferences in this config file; none in tests.
    pub fn keep_settings_in(&mut self, config_file: PathBuf) {
        self.settings.config_file = Some(config_file);
        self.reload_settings_file();
        self.settings.volume = self.settings.config.sound.volume;
        self.restore_whole_library();
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub(super) fn read_settings(&mut self) {
        let request = self.take_request_id();
        self.settings.request = Some(request);
        self.queries.send(QueryCommand::ReadSettings { request });
        self.list_outputs();
        self.reload_settings_file();
    }

    /// Ask which outputs there are now; the answer comes later.
    pub fn list_outputs(&self) {
        self.playback.send(PlaybackCommand::ListOutputs);
    }

    pub(super) fn settings_read(&mut self, request: RequestId, facts: SettingsFacts) {
        self.settings.receive(request, facts);
    }

    pub(super) fn outputs_listed(&mut self, outputs: Vec<String>) {
        self.settings.outputs = outputs;
    }

    pub(super) fn playing_through(&mut self, in_use: OutputInUse) {
        self.settings.playing_through = Some(in_use);
    }

    // ── Preferences ─────────────────────────────────────────────────────

    /// Save `text` as the setting's value, or say why it cannot be.
    pub fn save_readiness(&mut self, setting: ReadinessSetting, text: &str) -> Result<(), String> {
        let value: f64 = text
            .trim()
            .parse()
            .map_err(|_| "must be a number".to_string())?;
        let file = self.config_file()?;
        setting
            .save(&file, value)
            .map_err(|error| error.to_string())?;
        self.readiness_changed();
        Ok(())
    }

    pub fn reset_readiness(&mut self, setting: ReadinessSetting) {
        let reset = self
            .config_file()
            .and_then(|file| setting.reset(&file).map_err(|error| error.to_string()));
        match reset {
            Ok(()) => self.readiness_changed(),
            Err(reason) => self.warn(format!("Could not reset the value: {reason}")),
        }
    }

    /// Play through the output named, or the system default for `None`.
    pub fn choose_output(&mut self, name: Option<String>) {
        let saved = self.config_file().and_then(|file| {
            let file = ConfigFile::at(&file);
            match &name {
                Some(name) => file.set("sound", "output", name.as_str()),
                None => file.remove("sound", "output"),
            }
            .map_err(|error| error.to_string())
        });
        if let Err(reason) = saved {
            return self.warn(format!("Could not keep the sound output: {reason}"));
        }
        self.settings.playing_through = None;
        self.playback.send(PlaybackCommand::ChooseOutput(name));
        self.reload_settings_file();
    }

    /// How song keys are shown, everywhere.
    pub fn key_notation(&self) -> KeyNotation {
        self.settings.key_notation()
    }

    pub fn choose_key_notation(&mut self, notation: KeyNotation) {
        let saved = self.config_file().and_then(|file| {
            ConfigFile::at(&file)
                .set("keys", "notation", notation.name())
                .map_err(|error| error.to_string())
        });
        match saved {
            Ok(()) => self.reload_settings_file(),
            Err(reason) => self.warn(format!("Could not keep how song keys are shown: {reason}")),
        }
    }

    /// Play at this volume from now on, without saving it yet.
    pub fn change_volume(&mut self, volume: Volume) {
        self.settings.volume = volume;
        self.playback.send(PlaybackCommand::SetVolume(volume));
    }

    /// Save the volume now, for the next time the app opens.
    pub fn keep_volume(&mut self) {
        let percent = i64::from(self.settings.volume.percent());
        let saved = self.config_file().and_then(|file| {
            ConfigFile::at(&file)
                .set("sound", "volume", percent)
                .map_err(|error| error.to_string())
        });
        if let Err(reason) = saved {
            self.warn(format!("Could not keep the volume: {reason}"));
        }
    }

    fn readiness_changed(&mut self) {
        self.reload_settings_file();
        self.refresh_readiness();
    }

    fn config_file(&self) -> Result<PathBuf, String> {
        self.settings
            .config_file
            .clone()
            .ok_or_else(|| "there is no config file".to_string())
    }

    pub(super) fn reload_settings_file(&mut self) {
        if let Err(error) = self.settings.reload_config() {
            self.warn(format!("{error:#}"));
        }
    }

    // ── The library and the models ──────────────────────────────────────

    pub fn back_up_library(&mut self) {
        self.start_job(JobKind::BackUp);
    }

    /// Queue the BPMs of this kind; they wait in Sources for approval.
    pub fn queue_bpm_writes(&mut self, kind: BpmKind) {
        let request = self.take_request_id();
        self.queries
            .send(QueryCommand::QueueBpmWrites { request, kind });
    }

    pub(super) fn bpm_writes_queued(&mut self, songs: usize) {
        self.inform(format!(
            "{} wait in Sources for your approval.",
            counted(songs, "BPM")
        ));
        self.read_settings();
        self.refresh_sources();
    }

    /// Ask the user to confirm `action`, unless something running rules it out.
    pub fn ask_to(&mut self, action: Confirming) {
        match self.why_not(&action) {
            Some(reason) => self.warn(reason),
            None => self.settings.confirming = Some(action),
        }
    }

    pub fn cancel_confirming(&mut self) {
        self.settings.confirming = None;
    }

    pub fn confirm(&mut self) {
        let Some(action) = self.settings.confirming.take() else {
            return;
        };
        if let Some(reason) = self.why_not(&action) {
            return self.warn(reason);
        }
        match action {
            Confirming::Restore(backup) => self.start_job(JobKind::Restore(backup)),
            Confirming::DeleteLibrary => self.start_job(JobKind::DeleteLibrary),
            Confirming::DeleteModels => self.start_job(JobKind::DeleteModels),
            Confirming::AnalyzeAgain { .. } => self.request_redo(Redo::Analysis),
            Confirming::ListenAgain { .. } => self.request_redo(Redo::Listening),
        }
    }

    /// Record the request; the update starts once it is recorded, so it
    /// plans with it.
    fn request_redo(&mut self, redo: Redo) {
        let request = self.take_request_id();
        self.queries
            .send(QueryCommand::RequestRedo { request, redo });
    }

    fn why_not(&self, action: &Confirming) -> Option<String> {
        if let Some(job) = &self.running_job {
            return Some(format!(
                "Wait for “{}” to finish first.",
                job_name(&job.kind)
            ));
        }
        let models_busy = matches!(self.learning, Learning::Updating(_))
            || (self.models.is_needed() && self.models.failure().is_none());
        (action == &Confirming::DeleteModels && models_busy)
            .then(|| "Wait for the model to finish downloading or learning first.".to_string())
    }

    pub(super) fn upkeep_reported(&mut self, report: &JobReport) {
        match report {
            JobReport::BackedUp(_) => self.inform("The library is backed up.".into()),
            JobReport::Restored { safety } => {
                self.inform(format!("Restored. {}", kept_as(safety)));
                self.reload_library();
            }
            JobReport::LibraryDeleted { safety } => {
                self.inform(format!("The library is deleted. {}", kept_as(safety)));
                self.reload_library();
                self.open_area(Area::Library);
            }
            JobReport::ModelsDeleted => self.inform(
                "The listening model is deleted. It downloads again the next time it is needed."
                    .into(),
            ),
            _ => {}
        }
        self.read_settings();
    }

    /// Everything shown may have changed, as on a fresh start.
    fn reload_library(&mut self) {
        self.playback.send(PlaybackCommand::Stop);
        self.load_library();
    }
}

fn kept_as(safety: &Backup) -> String {
    let name = safety
        .path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    format!("What it held before is kept in the backup {name}.")
}
