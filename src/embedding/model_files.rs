//! The CLAP model files: found in the Hugging Face cache, or downloaded to it.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

const REPO: &str = "Xenova/clap-htsat-unfused";
/// Pinned, so every stored embedding comes from the same weights.
const REVISION: &str = "c28f2883575e590e04d3146ff0713c2448d691ba";

pub struct ModelFile {
    name: &'static str,
    sha256: &'static str,
}

pub const AUDIO_MODEL: ModelFile = ModelFile {
    name: "onnx/audio_model.onnx",
    sha256: "a1c2b43c44f71e0fa841a4b86700886c199bf87699ea45632c4d831bc6c88957",
};
pub const TEXT_MODEL: ModelFile = ModelFile {
    name: "onnx/text_model.onnx",
    sha256: "6df7c51f2d78e236a03f2b816e613d538c815639d13644fe7c2124f439da9648",
};
pub const TOKENIZER: ModelFile = ModelFile {
    name: "tokenizer.json",
    sha256: "dc239041d98de27ffc3975473a1a23e3db4c937b23c138c38bbc66588bd247e5",
};

impl ModelFile {
    /// Where the file is on this machine, downloading it the first time.
    pub fn locate(&self) -> Result<PathBuf> {
        self.locate_in(&cache_dir()?, fetch)
    }

    fn locate_in<R: Read>(
        &self,
        cache: &Path,
        fetch: impl FnOnce(&str) -> Result<R>,
    ) -> Result<PathBuf> {
        let path = self.path_in(cache);
        if !path.is_file() {
            fetch(&self.url())
                .and_then(|body| self.save(body, &path))
                .with_context(|| format!("Failed to download {} from {REPO}", self.name))?;
        }
        Ok(path)
    }

    fn url(&self) -> String {
        format!(
            "https://huggingface.co/{REPO}/resolve/{REVISION}/{}",
            self.name
        )
    }

    /// Laid out as Hugging Face's own tools do, so a file either of them
    /// downloaded serves both.
    fn path_in(&self, cache: &Path) -> PathBuf {
        let repo = format!("models--{}", REPO.replace('/', "--"));
        cache
            .join(repo)
            .join("snapshots")
            .join(REVISION)
            .join(self.name)
    }

    /// The file appears at `path` only once it is complete and verified. The
    /// partial name is this process's own, so two downloads never mix.
    fn save(&self, body: impl Read, path: &Path) -> Result<()> {
        fs::create_dir_all(path.parent().context("a model file has a directory")?)?;
        let partial = path.with_extension(format!("{}.partial", std::process::id()));
        let saved = self
            .write_verified(body, &partial)
            .and_then(|()| Ok(fs::rename(&partial, path)?));
        if saved.is_err() {
            let _ = fs::remove_file(&partial);
        }
        saved
    }

    fn write_verified(&self, mut body: impl Read, path: &Path) -> Result<()> {
        let mut file = File::create(path)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let read = body.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            file.write_all(&buffer[..read])?;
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

fn fetch(url: &str) -> Result<impl Read + use<>> {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .build()
        .new_agent();
    Ok(agent.get(url).call()?.into_body().into_reader())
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

    const HELLO: ModelFile = ModelFile {
        name: "onnx/hello.onnx",
        sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
    };

    fn empty_cache(name: &str) -> PathBuf {
        let cache =
            std::env::temp_dir().join(format!("curria-models-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&cache);
        cache
    }

    fn no_network(_: &str) -> Result<&'static [u8]> {
        panic!("a file that is already here must not be downloaded")
    }

    #[test]
    fn a_file_is_downloaded_once() {
        let cache = empty_cache("once");

        HELLO.locate_in(&cache, |_| Ok(&b"hello"[..])).unwrap();
        let path = HELLO.locate_in(&cache, no_network).unwrap();

        assert_eq!(fs::read(path).unwrap(), b"hello");
    }

    #[test]
    fn a_download_cut_short_is_refused_and_tried_again() {
        let cache = empty_cache("short");

        assert!(HELLO.locate_in(&cache, |_| Ok(&b"hel"[..])).is_err());
        let path = HELLO.locate_in(&cache, |_| Ok(&b"hello"[..])).unwrap();

        assert_eq!(fs::read(path).unwrap(), b"hello");
    }

    #[test]
    fn a_failed_download_leaves_nothing_behind() {
        let cache = empty_cache("nothing");

        assert!(HELLO.locate_in(&cache, |_| Ok(&b"wrong"[..])).is_err());

        let directory = HELLO.path_in(&cache).parent().unwrap().to_path_buf();
        assert_eq!(fs::read_dir(directory).unwrap().count(), 0);
    }

    #[test]
    #[ignore = "downloads the tokenizer from Hugging Face"]
    fn the_tokenizer_downloads_from_hugging_face() {
        let cache = empty_cache("network");

        let path = TOKENIZER.locate_in(&cache, fetch).unwrap();

        assert!(path.is_file());
        fs::remove_dir_all(&cache).unwrap();
    }
}
