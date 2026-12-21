//! Model files: found in the Hugging Face cache, or downloaded to it.

use std::cell::Cell;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::infra::progress::Progress;

/// A Hugging Face model repository at one commit.
pub struct ModelRepo {
    id: &'static str,
    /// Pinned, so every stored embedding comes from the same weights.
    revision: &'static str,
}

const CLAP: ModelRepo = ModelRepo {
    id: "Xenova/clap-htsat-unfused",
    revision: "c28f2883575e590e04d3146ff0713c2448d691ba",
};

/// MuQ exported to ONNX by `scripts/export_muq.py`: layers 4-8, averaged.
/// Changing the export changes every embedding: bump `MUQ_VERSION` and the repo.
const MUQ: ModelRepo = ModelRepo {
    id: "ryanong7/curria-muq-large-l4-8-v1",
    revision: "0071201059bd70d50fd5df3e1ad6fece977f13d8",
};

pub struct ModelFile {
    repo: &'static ModelRepo,
    name: &'static str,
    sha256: &'static str,
}

pub const AUDIO_MODEL: ModelFile = ModelFile {
    repo: &CLAP,
    name: "onnx/audio_model.onnx",
    sha256: "a1c2b43c44f71e0fa841a4b86700886c199bf87699ea45632c4d831bc6c88957",
};
pub const TEXT_MODEL: ModelFile = ModelFile {
    repo: &CLAP,
    name: "onnx/text_model.onnx",
    sha256: "6df7c51f2d78e236a03f2b816e613d538c815639d13644fe7c2124f439da9648",
};
pub const TOKENIZER: ModelFile = ModelFile {
    repo: &CLAP,
    name: "tokenizer.json",
    sha256: "dc239041d98de27ffc3975473a1a23e3db4c937b23c138c38bbc66588bd247e5",
};

/// How far a download has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadProgress {
    pub received_bytes: u64,
    /// `None` when the server does not say how big the file is.
    pub total_bytes: Option<u64>,
}

/// A response body, with its length when the server gives one.
struct Download<R> {
    body: R,
    total_bytes: Option<u64>,
}

pub const MUQ_LOG_MEL: ModelFile = ModelFile {
    repo: &MUQ,
    name: "log_mel.onnx",
    sha256: "c985471e627a2395cccb9411ec9a24cb31f4a91b7aff802b5ae85349632fdcb6",
};
pub const MUQ_ENCODER: ModelFile = ModelFile {
    repo: &MUQ,
    name: "encoder.onnx",
    sha256: "2fe9cd381cdbd8d306062a985280b82e3c2543bcf31498a6c25ab6fa3ec8238e",
};

/// Every file the app needs before it can analyse music.
pub const ALL: [&ModelFile; 5] = [
    &AUDIO_MODEL,
    &TEXT_MODEL,
    &TOKENIZER,
    &MUQ_LOG_MEL,
    &MUQ_ENCODER,
];

/// Whether every model file is on this machine.
pub fn all_present() -> Result<bool> {
    for file in ALL {
        if !file.is_present()? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Download each missing model file, one after another. Each file starts its
/// own progress: a note naming it, then its bytes as weights.
pub fn download_missing(progress: &dyn Progress) -> Result<()> {
    for file in ALL {
        if progress.is_cancelled() {
            break;
        }
        if !file.is_present()? {
            progress.note(&format!("Downloading {}", file.name));
            file.locate_reporting(byte_weights(progress))?;
        }
    }
    Ok(())
}

/// Reports a download's bytes through `progress`: its size first, then each
/// chunk as it arrives.
fn byte_weights(progress: &dyn Progress) -> impl FnMut(DownloadProgress) {
    let reported = Cell::new(None::<u64>);
    move |download: DownloadProgress| {
        let previous = match reported.get() {
            Some(previous) => previous,
            None => {
                progress.start(download.total_bytes.unwrap_or(0));
                0
            }
        };
        progress.advance(download.received_bytes - previous);
        reported.set(Some(download.received_bytes));
    }
}

/// The folder holding both MuQ files, downloading them the first time.
pub fn muq_model_dir() -> Result<PathBuf> {
    MUQ_LOG_MEL.locate()?;
    let encoder = MUQ_ENCODER.locate()?;
    Ok(encoder
        .parent()
        .context("a model file has a directory")?
        .to_path_buf())
}

impl ModelFile {
    /// Where the file is on this machine, downloading it the first time.
    pub fn locate(&self) -> Result<PathBuf> {
        self.locate_reporting(|_| {})
    }

    /// Like [`ModelFile::locate`], telling `on_progress` how a download goes.
    pub fn locate_reporting(&self, on_progress: impl FnMut(DownloadProgress)) -> Result<PathBuf> {
        self.locate_in(&cache_dir()?, fetch, on_progress)
    }

    /// Whether the file is already on this machine.
    pub fn is_present(&self) -> Result<bool> {
        Ok(self.path_in(&cache_dir()?).is_file())
    }

    fn locate_in<R: Read>(
        &self,
        cache: &Path,
        fetch: impl FnOnce(&str) -> Result<Download<R>>,
        on_progress: impl FnMut(DownloadProgress),
    ) -> Result<PathBuf> {
        let path = self.path_in(cache);
        if !path.is_file() {
            fetch(&self.url())
                .and_then(|download| self.save(download, &path, on_progress))
                .with_context(|| {
                    format!("Failed to download {} from {}", self.name, self.repo.id)
                })?;
        }
        Ok(path)
    }

    fn url(&self) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo.id, self.repo.revision, self.name
        )
    }

    /// Laid out as Hugging Face's own tools do, so a file either of them
    /// downloaded serves both.
    fn path_in(&self, cache: &Path) -> PathBuf {
        let repo = format!("models--{}", self.repo.id.replace('/', "--"));
        cache
            .join(repo)
            .join("snapshots")
            .join(self.repo.revision)
            .join(self.name)
    }

    /// The file appears at `path` only once it is complete and verified. The
    /// partial name is this process's own, so two downloads never mix.
    fn save(
        &self,
        download: Download<impl Read>,
        path: &Path,
        on_progress: impl FnMut(DownloadProgress),
    ) -> Result<()> {
        fs::create_dir_all(path.parent().context("a model file has a directory")?)?;
        let partial = path.with_extension(format!("{}.partial", std::process::id()));
        let saved = self
            .write_verified(download, &partial, on_progress)
            .and_then(|()| Ok(fs::rename(&partial, path)?));
        if saved.is_err() {
            let _ = fs::remove_file(&partial);
        }
        saved
    }

    fn write_verified(
        &self,
        mut download: Download<impl Read>,
        path: &Path,
        mut on_progress: impl FnMut(DownloadProgress),
    ) -> Result<()> {
        let mut file = File::create(path)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0; 64 * 1024];
        let mut received_bytes = 0;
        loop {
            let read = download.body.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            file.write_all(&buffer[..read])?;
            received_bytes += read as u64;
            on_progress(DownloadProgress {
                received_bytes,
                total_bytes: download.total_bytes,
            });
        }
        ensure!(
            hex(&hasher.finalize()) == self.sha256,
            "the download is incomplete or damaged"
        );
        Ok(())
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn fetch(url: &str) -> Result<Download<impl Read + use<>>> {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .build()
        .new_agent();
    let body = agent.get(url).call()?.into_body();
    Ok(Download {
        total_bytes: body.content_length(),
        body: body.into_reader(),
    })
}

/// Hugging Face's cache directory, by the same rules its own tools follow.
fn cache_dir() -> Result<PathBuf> {
    let from_env = |name| std::env::var_os(name).map(PathBuf::from);
    from_env("HF_HUB_CACHE")
        .or_else(|| from_env("HUGGINGFACE_HUB_CACHE"))
        .or_else(|| Some(from_env("HF_HOME")?.join("hub")))
        .or_else(|| Some(from_env("XDG_CACHE_HOME")?.join("huggingface/hub")))
        .or_else(|| Some(std::env::home_dir()?.join(".cache/huggingface/hub")))
        .context("Cannot tell where to keep model files: there is no home directory")
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_REPO: ModelRepo = ModelRepo {
        id: "someone/hello",
        revision: "0123abc",
    };

    const HELLO: ModelFile = ModelFile {
        repo: &TEST_REPO,
        name: "onnx/hello.onnx",
        sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
    };

    fn empty_cache(name: &str) -> PathBuf {
        let cache =
            std::env::temp_dir().join(format!("curria-models-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&cache);
        cache
    }

    fn no_network(_: &str) -> Result<Download<&'static [u8]>> {
        panic!("a file that is already here must not be downloaded")
    }

    fn serving(bytes: &'static [u8]) -> impl FnOnce(&str) -> Result<Download<&'static [u8]>> {
        move |_| {
            Ok(Download {
                body: bytes,
                total_bytes: Some(bytes.len() as u64),
            })
        }
    }

    fn ignore_progress(_: DownloadProgress) {}

    #[test]
    fn a_file_is_downloaded_once() {
        let cache = empty_cache("once");

        HELLO
            .locate_in(&cache, serving(b"hello"), ignore_progress)
            .unwrap();
        let path = HELLO
            .locate_in(&cache, no_network, ignore_progress)
            .unwrap();

        assert_eq!(fs::read(path).unwrap(), b"hello");
    }

    #[test]
    fn a_download_cut_short_is_refused_and_tried_again() {
        let cache = empty_cache("short");

        assert!(
            HELLO
                .locate_in(&cache, serving(b"hel"), ignore_progress)
                .is_err()
        );
        let path = HELLO
            .locate_in(&cache, serving(b"hello"), ignore_progress)
            .unwrap();

        assert_eq!(fs::read(path).unwrap(), b"hello");
    }

    #[test]
    fn a_failed_download_leaves_nothing_behind() {
        let cache = empty_cache("nothing");

        assert!(
            HELLO
                .locate_in(&cache, serving(b"wrong"), ignore_progress)
                .is_err()
        );

        let directory = HELLO.path_in(&cache).parent().unwrap().to_path_buf();
        assert_eq!(fs::read_dir(directory).unwrap().count(), 0);
    }

    #[test]
    fn progress_counts_up_to_the_whole_file() {
        let cache = empty_cache("progress");
        let mut last = None;

        HELLO
            .locate_in(&cache, serving(b"hello"), |progress| last = Some(progress))
            .unwrap();

        assert_eq!(
            last,
            Some(DownloadProgress {
                received_bytes: 5,
                total_bytes: Some(5),
            })
        );
    }

    #[derive(Default)]
    struct RecordedProgress {
        total: Cell<Option<u64>>,
        completed: Cell<u64>,
    }

    // Only ever used from the test's own thread.
    unsafe impl Sync for RecordedProgress {}

    impl Progress for RecordedProgress {
        fn start(&self, total_weight: u64) {
            self.total.set(Some(total_weight));
        }

        fn advance(&self, weight: u64) {
            self.completed.set(self.completed.get() + weight);
        }
    }

    #[test]
    fn a_download_reports_its_size_and_then_its_bytes() {
        let cache = empty_cache("weights");
        let progress = RecordedProgress::default();

        HELLO
            .locate_in(&cache, serving(b"hello"), byte_weights(&progress))
            .unwrap();

        assert_eq!(progress.total.get(), Some(5));
        assert_eq!(progress.completed.get(), 5);
    }

    #[test]
    fn a_file_is_kept_under_its_own_repo_and_revision() {
        let cache = empty_cache("layout");

        let path = HELLO
            .locate_in(&cache, serving(b"hello"), ignore_progress)
            .unwrap();

        assert_eq!(
            path,
            cache.join("models--someone--hello/snapshots/0123abc/onnx/hello.onnx")
        );
    }

    #[test]
    fn a_file_is_fetched_from_its_own_repo_and_revision() {
        assert_eq!(
            HELLO.url(),
            "https://huggingface.co/someone/hello/resolve/0123abc/onnx/hello.onnx"
        );
    }

    /// CI runs this before the tests, so tests that analyse music find
    /// every model file in the cache.
    #[test]
    #[ignore = "downloads every model file, about 1.5 GB, from Hugging Face"]
    fn every_model_file_downloads() {
        for file in ALL {
            assert!(file.locate().unwrap().is_file(), "{}", file.name);
        }
    }

    #[test]
    #[ignore = "downloads the tokenizer from Hugging Face"]
    fn the_tokenizer_downloads_from_hugging_face() {
        let cache = empty_cache("network");

        let path = TOKENIZER.locate_in(&cache, fetch, ignore_progress).unwrap();

        assert!(path.is_file());
        fs::remove_dir_all(&cache).unwrap();
    }
}
