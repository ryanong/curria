//! Path arithmetic done on the text of a path, never through the filesystem,
//! so symlinked roots (`/tmp` → `/private/tmp`) do not change identities.

use anyhow::Result;
use std::path::{Component, Path, PathBuf};

/// `path` made absolute against the working directory, with `.` and `..`
/// resolved lexically.
pub fn normalize(path: &Path) -> Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let mut normalized = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other),
        }
    }
    Ok(normalized)
}

/// `path` relative to `base`, joined with `/`, when `path` lies under it.
pub fn relative_id(base: &Path, path: &Path) -> Option<String> {
    let rest = path.strip_prefix(base).ok()?;
    Some(slash_joined(rest))
}

/// The relative path from directory `from` to `to`, joined with `/`, as a
/// playlist entry written beside other relative entries.
pub fn relative_entry(from: &Path, to: &Path) -> String {
    let from: Vec<_> = from.components().collect();
    let to_components: Vec<_> = to.components().collect();
    let shared = from
        .iter()
        .zip(&to_components)
        .take_while(|(a, b)| a == b)
        .count();
    let mut parts: Vec<String> = vec!["..".to_string(); from.len() - shared];
    parts.extend(
        to_components[shared..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    parts.join("/")
}

fn slash_joined(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}
