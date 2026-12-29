//! Pair copies of a song one to one: by file name first, then in any order.

use std::collections::HashSet;
use std::path::Path;

use crate::catalog::TrackId;

/// A missing track and a new track found to be the same song.
#[derive(Debug, Clone)]
pub struct SameSong {
    pub missing: TrackId,
    pub missing_path: String,
    pub new: TrackId,
    pub new_path: String,
}

impl SameSong {
    fn shares_file_name(&self) -> bool {
        file_name(&self.missing_path) == file_name(&self.new_path)
    }
}

fn file_name(path: &str) -> Option<String> {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
}

/// As many pairs as pair up, each track in at most one.
pub fn pair_copies(found: &[SameSong]) -> Vec<SameSong> {
    let (named, unnamed): (Vec<_>, Vec<_>) = found.iter().partition(|same| same.shares_file_name());
    let mut used = HashSet::new();
    let mut pairs = Vec::new();
    for same in named.into_iter().chain(unnamed) {
        if used.contains(&same.missing) || used.contains(&same.new) {
            continue;
        }
        used.insert(same.missing);
        used.insert(same.new);
        pairs.push(same.clone());
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(missing: i64, missing_path: &str, new: i64, new_path: &str) -> SameSong {
        SameSong {
            missing: TrackId(missing),
            missing_path: missing_path.into(),
            new: TrackId(new),
            new_path: new_path.into(),
        }
    }

    fn pairs(found: &[SameSong]) -> Vec<(i64, i64)> {
        pair_copies(found)
            .iter()
            .map(|p| (p.missing.0, p.new.0))
            .collect()
    }

    #[test]
    fn two_copies_each_side_pair_by_file_name() {
        let found = [
            same(1, "/nico/a/Song.m4a", 10, "/music/Song 1.m4a"),
            same(1, "/nico/a/Song.m4a", 11, "/music/song.m4a"),
            same(2, "/nico/b/Song 1.m4a", 10, "/music/Song 1.m4a"),
            same(2, "/nico/b/Song 1.m4a", 11, "/music/song.m4a"),
        ];

        assert_eq!(pairs(&found), vec![(1, 11), (2, 10)]);
    }

    #[test]
    fn one_missing_copy_takes_one_of_two_new_copies() {
        let found = [
            same(1, "/nico/x.m4a", 10, "/music/y.m4a"),
            same(1, "/nico/x.m4a", 11, "/music/z.m4a"),
        ];

        assert_eq!(pairs(&found), vec![(1, 10)]);
    }
}
