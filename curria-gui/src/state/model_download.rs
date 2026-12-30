//! Getting the listening models: each missing file and how far it has come.

use curria::DownloadProgress;

use super::{Area, LibraryState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    Waiting,
    Downloading,
    Done,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelFileRow {
    pub name: &'static str,
    pub received_bytes: u64,
    /// `None` until the server says how big the file is.
    pub total_bytes: Option<u64>,
    pub state: FileState,
}

impl ModelFileRow {
    fn waiting(name: &'static str) -> Self {
        Self {
            name,
            received_bytes: 0,
            total_bytes: None,
            state: FileState::Waiting,
        }
    }

    /// What the file is doing, in words.
    pub fn detail(&self) -> String {
        match (self.state, self.total_bytes) {
            (FileState::Waiting, _) => "waiting".into(),
            (FileState::Done, _) => "downloaded".into(),
            (FileState::Failed, _) => "did not finish".into(),
            (FileState::Downloading, Some(total)) => {
                format!("{} of {}", size(self.received_bytes), size(total))
            }
            (FileState::Downloading, None) => size(self.received_bytes),
        }
    }

    /// How much of the file is here, once its size is known.
    pub fn fraction(&self) -> Option<f32> {
        match self.state {
            FileState::Done => Some(1.0),
            _ => self
                .total_bytes
                .filter(|&total| total > 0)
                .map(|total| self.received_bytes as f32 / total as f32),
        }
    }
}

/// The missing model files, from the first look until every one is here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelDownload {
    files: Vec<ModelFileRow>,
    failure: Option<String>,
    /// Whether the files have been looked for yet.
    looked: bool,
}

impl ModelDownload {
    /// The files found missing, all still to download.
    pub fn missing(&mut self, names: Vec<&'static str>) {
        self.files = names.into_iter().map(ModelFileRow::waiting).collect();
        self.failure = None;
        self.looked = true;
    }

    pub fn progressed(&mut self, name: &str, progress: DownloadProgress) {
        let row = self.row(name);
        row.state = FileState::Downloading;
        row.received_bytes = progress.received_bytes;
        row.total_bytes = progress.total_bytes;
    }

    pub fn downloaded(&mut self, name: &str) {
        self.row(name).state = FileState::Done;
    }

    pub fn failed(&mut self, name: &str, reason: String) {
        self.row(name).state = FileState::Failed;
        self.failure = Some(reason);
    }

    /// Whether files are missing, so the download screen is wanted.
    pub fn is_needed(&self) -> bool {
        self.files.iter().any(|file| file.state != FileState::Done)
    }

    /// Whether every missing file has arrived.
    pub fn is_complete(&self) -> bool {
        self.looked && !self.is_needed()
    }

    pub fn files(&self) -> &[ModelFileRow] {
        &self.files
    }

    /// Why the download stopped, until it is tried again.
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    fn row(&mut self, name: &str) -> &mut ModelFileRow {
        self.files
            .iter_mut()
            .find(|file| file.name == name)
            .unwrap_or_else(|| panic!("{name} is not a missing model file"))
    }
}

/// Bytes in megabytes, or gigabytes past a thousand.
pub fn size(bytes: u64) -> String {
    let megabytes = bytes as f64 / 1_000_000.0;
    if megabytes >= 1000.0 {
        format!("{:.1} GB", megabytes / 1000.0)
    } else {
        format!("{megabytes:.0} MB")
    }
}

impl LibraryState {
    /// Download the missing model files: at start, and to try again.
    pub fn get_models(&mut self) {
        self.model_files.get_models();
    }

    pub fn models(&self) -> &ModelDownload {
        &self.models
    }

    /// The download screen opens at start while files are missing.
    pub(super) fn model_files_missing(&mut self, names: Vec<&'static str>) {
        let first_look = !self.models.looked;
        self.models.missing(names);
        if first_look && self.models.is_needed() && self.navigation.is_open(&Area::Library) {
            self.open_area(Area::Models);
        }
        if self.models.is_complete() {
            self.prepare_search();
        }
    }

    /// Once the last file is here, listening can start.
    pub(super) fn model_file_downloaded(&mut self, name: &str) {
        self.models.downloaded(name);
        if !self.models.is_complete() {
            return;
        }
        self.prepare_search();
        if self.navigation.is_open(&Area::Models) {
            self.open_area(Area::Sources);
        }
        if !self.sources.needs_home() {
            self.update_library();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn halfway() -> DownloadProgress {
        DownloadProgress {
            received_bytes: 50,
            total_bytes: Some(100),
        }
    }

    #[test]
    fn missing_files_are_needed_until_each_is_downloaded() {
        let mut download = ModelDownload::default();
        download.missing(vec!["tokenizer.json", "encoder.onnx"]);

        download.downloaded("tokenizer.json");

        assert!(download.is_needed());
    }

    #[test]
    fn the_download_is_complete_once_every_file_has_arrived() {
        let mut download = ModelDownload::default();
        download.missing(vec!["tokenizer.json"]);

        download.downloaded("tokenizer.json");

        assert!(download.is_complete());
    }

    #[test]
    fn nothing_is_complete_before_the_files_are_looked_for() {
        assert!(!ModelDownload::default().is_complete());
    }

    #[test]
    fn a_file_shows_how_much_of_it_has_arrived() {
        let mut download = ModelDownload::default();
        download.missing(vec!["encoder.onnx"]);

        download.progressed("encoder.onnx", halfway());

        assert_eq!(download.files()[0].fraction(), Some(0.5));
    }

    #[test]
    fn a_downloading_file_says_how_much_of_it_has_arrived() {
        let mut download = ModelDownload::default();
        download.missing(vec!["encoder.onnx"]);

        download.progressed(
            "encoder.onnx",
            DownloadProgress {
                received_bytes: 312_000_000,
                total_bytes: Some(1_240_000_000),
            },
        );

        assert_eq!(download.files()[0].detail(), "312 MB of 1.2 GB");
    }

    #[test]
    fn a_failure_names_its_file_and_keeps_the_reason() {
        let mut download = ModelDownload::default();
        download.missing(vec!["tokenizer.json", "encoder.onnx"]);

        download.failed("encoder.onnx", "No internet connection".into());

        assert_eq!(download.files()[1].state, FileState::Failed);
        assert_eq!(download.failure(), Some("No internet connection"));
    }

    #[test]
    fn trying_again_clears_the_failure() {
        let mut download = ModelDownload::default();
        download.missing(vec!["encoder.onnx"]);
        download.failed("encoder.onnx", "No internet connection".into());

        download.missing(vec!["encoder.onnx"]);

        assert_eq!(download.failure(), None);
    }
}
