//! Model files: found in the Hugging Face cache, or downloaded to it.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// A Hugging Face model repository at one commit.
pub struct ModelRepo {
    id: &'static str,
    /// Pinned, so every stored embedding comes from the same weights.
    revision: &'static str,
}

/// MuQ-MuLan exported to ONNX by `scripts/export_muq_mulan.py`. Changing the
/// export changes every embedding: bump `VERSION` and the repo.
const MUQ_MULAN: ModelRepo = ModelRepo {
    id: "ryanong7/curria-muq-mulan-large-l4-8-v1",
    revision: "13a99de36a2ba0ee647da1f194ceaf1b277291a4",
};

/// Where a model comes from and the licence it is under, as the README
/// credits it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelCredit {
    pub name: &'static str,
    /// What the app uses it for.
    pub used_for: &'static str,
    /// The repository Curria downloads it from.
    pub source: &'static str,
    pub licence: &'static str,
}

pub const MODEL_CREDITS: [ModelCredit; 1] = [ModelCredit {
    name: "MuQ-MuLan",
    used_for: "search, sound tags and personal tags",
    source: MUQ_MULAN.id,
    licence: "CC BY-NC 4.0, for non-commercial use only",
}];

pub struct ModelFile {
    repo: &'static ModelRepo,
    name: &'static str,
    sha256: &'static str,
}

pub const LOG_MEL: ModelFile = ModelFile {
    repo: &MUQ_MULAN,
    name: "log_mel.onnx",
    sha256: "c985471e627a2395cccb9411ec9a24cb31f4a91b7aff802b5ae85349632fdcb6",
};
pub const AUDIO_ENCODER: ModelFile = ModelFile {
    repo: &MUQ_MULAN,
    name: "encoder.onnx",
    sha256: "6acebee490680077376e3d568fcb8e0015cb05df47b7bcfe6350a5d0cd70f27e",
};
pub const TEXT_ENCODER: ModelFile = ModelFile {
    repo: &MUQ_MULAN,
    name: "text.onnx",
    sha256: "3bdcc2e288578771a3ca72122bcbf17366f6cf9b713460ceb864dd469af21f3f",
};
pub const TOKENIZER: ModelFile = ModelFile {
    repo: &MUQ_MULAN,
    name: "tokenizer.json",
    sha256: "731e1996faabac80f811f7f93ece9503167b394c56f4cbb9b20e4d7ac351be33",
};

/// Every file the app needs before it can listen to music and search by sound.
pub const ALL: [&ModelFile; 4] = [&TOKENIZER, &TEXT_ENCODER, &LOG_MEL, &AUDIO_ENCODER];

/// How far a download has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadProgress {
    pub received_bytes: u64,
    /// `None` when the server does not say how big the file is.
    pub total_bytes: Option<u64>,
}

/// How long the server may stay silent before a download fails. A slow
/// download that keeps moving is never cut off.
const LONGEST_SILENCE: Duration = Duration::from_secs(30);

/// A response body, with its length when the server gives one.
struct Download<R> {
    body: R,
    total_bytes: Option<u64>,
}

/// Whether every model file is on this machine.
pub fn all_present() -> Result<bool> {
    for file in ALL {
        if !file.is_present()? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The model files not yet on this machine, in download order.
pub fn missing() -> Result<Vec<&'static ModelFile>> {
    let mut missing = Vec::new();
    for file in ALL {
        if !file.is_present()? {
            missing.push(file);
        }
    }
    Ok(missing)
}

/// The folder the model files are kept in, shared with Hugging Face's tools.
pub fn folder() -> Result<PathBuf> {
    cache_dir()
}

/// Disk the model files use, counting only the files Curria downloads.
pub fn size_on_disk() -> Result<u64> {
    Ok(size_in(&cache_dir()?))
}

/// Delete the files Curria downloads, never other files in the shared cache.
/// They are downloaded again the next time they are needed.
pub fn delete_all() -> Result<()> {
    delete_in(&cache_dir()?)?;
    delete_compiled_models()
}

/// CoreML's compiled copies of the models, which it rebuilds when needed.
fn delete_compiled_models() -> Result<()> {
    let compiled = crate::infra::paths::coreml_cache_dir()?;
    if compiled.exists() {
        fs::remove_dir_all(&compiled)
            .with_context(|| format!("Failed to delete {}", compiled.display()))?;
    }
    Ok(())
}

fn size_in(cache: &Path) -> u64 {
    ALL.iter()
        .filter_map(|file| fs::metadata(file.path_in(cache)).ok())
        .map(|metadata| metadata.len())
        .sum()
}

fn delete_in(cache: &Path) -> Result<()> {
    for file in ALL {
        let path = file.path_in(cache);
        if fs::symlink_metadata(&path).is_ok() {
            fs::remove_file(&path)
                .with_context(|| format!("Failed to delete {}", path.display()))?;
        }
    }
    Ok(())
}

/// The folder holding the audio half's files, downloading them the first time.
pub fn audio_model_dir() -> Result<PathBuf> {
    let locate = |file: &ModelFile| {
        file.locate()
            .context("The listening model could not be downloaded")
    };
    locate(&LOG_MEL)?;
    let encoder = locate(&AUDIO_ENCODER)?;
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

    /// The file's path inside its repository, such as `encoder.onnx`.
    pub fn name(&self) -> &'static str {
        self.name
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
    fetch_within(url, LONGEST_SILENCE)
}

fn fetch_within(url: &str, longest_silence: Duration) -> Result<Download<impl Read + use<>>> {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(longest_silence))
        .timeout_per_read(Some(longest_silence))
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
    use std::net::TcpListener;
    use std::thread;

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

    fn place(cache: &Path, file: &ModelFile, bytes: &[u8]) -> PathBuf {
        let path = file.path_in(cache);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn the_readme_credits_every_model_with_its_source_and_licence() {
        let readme = include_str!("../../README.md");

        for credit in MODEL_CREDITS {
            assert!(readme.contains(credit.source), "{} source", credit.name);
            assert!(readme.contains(credit.licence), "{} licence", credit.name);
        }
    }

    #[test]
    fn deleting_models_keeps_other_files_in_the_cache() {
        let cache = empty_cache("delete");
        let ours = place(&cache, &TOKENIZER, b"ours");
        let theirs = place(&cache, &HELLO, b"theirs");

        delete_in(&cache).unwrap();

        assert!(!ours.exists());
        assert!(theirs.exists());
    }

    #[test]
    fn the_size_counts_only_curria_files() {
        let cache = empty_cache("size");
        place(&cache, &TOKENIZER, b"four");
        place(&cache, &AUDIO_ENCODER, b"six!!!");
        place(&cache, &HELLO, b"not counted");

        assert_eq!(size_in(&cache), 10);
    }

    #[test]
    fn a_deleted_model_is_downloaded_again() {
        let cache = empty_cache("again");
        place(&cache, &TOKENIZER, b"ours");
        delete_in(&cache).unwrap();

        let mut fetched = false;
        let _ = TOKENIZER.locate_in(
            &cache,
            |_| {
                fetched = true;
                serving(b"x")("")
            },
            ignore_progress,
        );

        assert!(fetched);
    }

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

    /// The address of a server that sends `start` of a longer file, then nothing.
    fn server_that_goes_silent_after(start: &'static [u8]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            let _ = connection.read(&mut [0; 1024]).unwrap();
            connection
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n")
                .unwrap();
            connection.write_all(start).unwrap();
            thread::park();
        });
        url
    }

    #[test]
    fn a_download_that_goes_silent_fails_and_leaves_nothing_behind() {
        let cache = empty_cache("silent");
        let url = server_that_goes_silent_after(b"hel");

        let error = HELLO
            .locate_in(
                &cache,
                |_| fetch_within(&url, Duration::from_millis(200)),
                ignore_progress,
            )
            .unwrap_err();

        assert!(format!("{error:#}").contains("timeout"), "{error:#}");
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
    #[ignore = "downloads every model file, about 2.2 GB, from Hugging Face"]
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
