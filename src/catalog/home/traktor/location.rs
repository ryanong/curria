//! Traktor's file locations: a `VOLUME`, a `DIR` whose separators are `/:`,
//! and a `FILE`. Joined, they are the key a playlist entry names a track by,
//! e.g. `Macintosh HD/:Users/:me/:Music/:a.mp3`.

use std::path::{Path, PathBuf};

const SEPARATOR: &str = "/:";

/// Where macOS mounts volumes other than the startup disk.
const MAC_VOLUMES: &str = "/Volumes/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraktorLocation {
    pub volume: String,
    pub dir: String,
    pub file: String,
}

impl TraktorLocation {
    /// The location of `path`, a macOS path (`/Users/me/a.mp3`, or
    /// `/Volumes/Disk/a.mp3` on another disk) or a Windows one
    /// (`C:\Users\me\a.mp3`). `startup_volume` names the macOS startup disk.
    pub fn from_path(path: &str, startup_volume: &str) -> Self {
        if is_windows_drive(&path[..path.len().min(2)]) {
            let (volume, rest) = path.split_at(2);
            return Self::from_parts(volume, rest.split('\\'));
        }
        match path.strip_prefix(MAC_VOLUMES) {
            Some(rest) => {
                let (volume, rest) = rest.split_once('/').unwrap_or((rest, ""));
                Self::from_parts(volume, rest.split('/'))
            }
            None => Self::from_parts(startup_volume, path.split('/')),
        }
    }

    fn from_parts<'a>(volume: &str, parts: impl Iterator<Item = &'a str>) -> Self {
        let mut parts: Vec<&str> = parts.filter(|p| !p.is_empty()).collect();
        let file = parts.pop().unwrap_or_default().to_string();
        let dir: String = parts.iter().map(|p| format!("{SEPARATOR}{p}")).collect();
        Self {
            volume: volume.to_string(),
            dir: format!("{dir}{SEPARATOR}"),
            file,
        }
    }

    /// The key playlist entries use for this track.
    pub fn key(&self) -> String {
        format!("{}{}{}", self.volume, self.dir, self.file)
    }

    /// A streaming service's track (Beatport, Beatsource), not a file. Its
    /// volume looks like `beatport:`, unlike a Windows drive's `C:`.
    pub fn is_streaming(&self) -> bool {
        self.volume.contains("://")
            || (self.volume.ends_with(':') && !is_windows_drive(&self.volume))
    }

    /// The file this location names on this computer.
    pub fn path(&self) -> PathBuf {
        self.path_given(is_startup_volume(&self.volume))
    }

    fn path_given(&self, on_startup_volume: bool) -> PathBuf {
        let dirs = self.dir.split(SEPARATOR).filter(|d| !d.is_empty());
        if is_windows_drive(&self.volume) {
            let mut path = format!("{}\\", self.volume);
            for dir in dirs {
                path.push_str(dir);
                path.push('\\');
            }
            path.push_str(&self.file);
            return PathBuf::from(path);
        }
        let mut path = match on_startup_volume {
            true => PathBuf::from("/"),
            false => Path::new(MAC_VOLUMES).join(&self.volume),
        };
        path.extend(dirs);
        path.join(&self.file)
    }
}

fn is_windows_drive(volume: &str) -> bool {
    let bytes = volume.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// macOS links the startup disk's name under `/Volumes` to `/`. A volume
/// that is not mounted is taken to be the startup disk too, as on a computer
/// whose disk was renamed.
fn is_startup_volume(volume: &str) -> bool {
    let mount = Path::new(MAC_VOLUMES).join(volume);
    match std::fs::canonicalize(&mount) {
        Ok(target) => target == Path::new("/"),
        Err(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location(volume: &str, dir: &str, file: &str) -> TraktorLocation {
        TraktorLocation {
            volume: volume.into(),
            dir: dir.into(),
            file: file.into(),
        }
    }

    #[test]
    fn key_joins_volume_dir_and_file() {
        let a = location("Macintosh HD", "/:Users/:me/:Music/:", "a.mp3");

        assert_eq!(a.key(), "Macintosh HD/:Users/:me/:Music/:a.mp3");
    }

    #[test]
    fn a_startup_disk_location_is_a_path_from_the_root() {
        let a = location("Macintosh HD", "/:Users/:me/:Music/:", "a.mp3");

        assert_eq!(a.path_given(true), PathBuf::from("/Users/me/Music/a.mp3"));
    }

    #[test]
    fn another_mac_disk_is_under_volumes() {
        let a = location("Gigs", "/:Music/:", "a.mp3");

        assert_eq!(
            a.path_given(false),
            PathBuf::from("/Volumes/Gigs/Music/a.mp3")
        );
    }

    #[test]
    fn a_windows_location_is_a_drive_path() {
        let a = location("C:", "/:Users/:me/:Music/:", "a.mp3");

        assert_eq!(
            a.path_given(false),
            PathBuf::from("C:\\Users\\me\\Music\\a.mp3")
        );
    }

    #[test]
    fn mac_paths_encode_back_to_their_location() {
        assert_eq!(
            TraktorLocation::from_path("/Users/me/Music/a.mp3", "Macintosh HD"),
            location("Macintosh HD", "/:Users/:me/:Music/:", "a.mp3")
        );
        assert_eq!(
            TraktorLocation::from_path("/Volumes/Gigs/Music/a.mp3", "Macintosh HD"),
            location("Gigs", "/:Music/:", "a.mp3")
        );
    }

    #[test]
    fn windows_paths_encode_back_to_their_location() {
        let a = TraktorLocation::from_path("C:\\Users\\me\\a.mp3", "Macintosh HD");

        assert_eq!(a, location("C:", "/:Users/:me/:", "a.mp3"));
    }

    #[test]
    fn streaming_volumes_are_not_windows_drives() {
        assert!(location("beatport:", "/:", "123").is_streaming());
        assert!(!location("C:", "/:", "a.mp3").is_streaming());
        assert!(!location("Macintosh HD", "/:", "a.mp3").is_streaming());
    }
}
