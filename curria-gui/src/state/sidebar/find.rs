//! Sets, folders and tags found by the words typed in the sidebar.

use curria::{SongTarget, closest_names};

use super::Area;
use super::contents::{Contents, Shelved};

/// A found set or folder, with the folders it is in: "Gigs / 2026".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundSet {
    pub item: Shelved,
    pub name: String,
    pub path: Option<String>,
}

/// What the typed words find, best match first in each group.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FoundNames {
    pub sets: Vec<FoundSet>,
    pub personal_tags: Vec<String>,
    pub sound_tags: Vec<String>,
}

/// What choosing something in the sidebar opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarChoice {
    Area(Area),
    Folder(curria::sets::FolderId),
}

impl SidebarChoice {
    /// Where a song dropped on it goes.
    pub fn song_target(&self) -> Option<SongTarget> {
        match self {
            Self::Area(area) => area.song_target(),
            Self::Folder(_) => None,
        }
    }
}

impl From<Shelved> for SidebarChoice {
    fn from(item: Shelved) -> Self {
        match item {
            Shelved::Folder(folder) => Self::Folder(folder),
            Shelved::Set(set) => Self::Area(Area::Set(set)),
        }
    }
}

impl FoundNames {
    /// Every result, top to bottom.
    pub fn choices(&self) -> Vec<SidebarChoice> {
        let personal = self.personal_tags.iter().cloned().map(Area::PersonalTag);
        let sounds = self.sound_tags.iter().cloned().map(Area::SoundTag);
        self.sets
            .iter()
            .map(|found| found.item.into())
            .chain(personal.chain(sounds).map(SidebarChoice::Area))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.sets.is_empty() && self.personal_tags.is_empty() && self.sound_tags.is_empty()
    }
}

pub fn find(contents: &Contents) -> FoundNames {
    FoundNames {
        sets: found_sets(contents),
        personal_tags: found_tags(contents.typed, contents.personal_tags),
        sound_tags: found_tags(contents.typed, contents.sound_tags),
    }
}

fn found_sets(contents: &Contents) -> Vec<FoundSet> {
    let tree = contents.tree();
    let folders = contents
        .folders
        .iter()
        .map(|folder| (Shelved::Folder(folder.id), &folder.name, folder.parent));
    let sets = contents
        .sets
        .iter()
        .map(|set| (Shelved::Set(set.id), &set.name, set.folder));
    let shelved: Vec<_> = folders.chain(sets).collect();
    closest_names(
        contents.typed,
        shelved.iter().map(|(_, name, _)| name.as_str()),
    )
    .into_iter()
    .map(|index| {
        let (item, name, folder) = shelved[index];
        FoundSet {
            item,
            name: name.clone(),
            path: folder.map(|folder| tree.path(folder)),
        }
    })
    .collect()
}

fn found_tags(typed: &str, tags: &[String]) -> Vec<String> {
    closest_names(typed, tags.iter().map(String::as_str))
        .into_iter()
        .map(|index| tags[index].clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::sidebar::contents::tests::{contents, folder, set};

    fn names(found: &FoundNames) -> Vec<&str> {
        found.sets.iter().map(|found| found.name.as_str()).collect()
    }

    #[test]
    fn sets_and_tags_are_found_in_their_groups_with_the_folders_a_set_is_in() {
        let folders = [
            folder(1, "Gigs", None, false),
            folder(2, "2026", Some(1), false),
        ];
        let sets = [set(1, "Floor work", Some(2)), set(2, "Sunday", None)];
        let typed = Contents {
            personal_tags: &["FLOWING".to_string(), "STILL".to_string()],
            sound_tags: &["flute".to_string(), "piano".to_string()],
            typed: "fl",
            ..contents(&folders, &sets)
        };

        let found = find(&typed);

        assert_eq!(names(&found), ["Floor work"]);
        assert_eq!(found.sets[0].path.as_deref(), Some("Gigs / 2026"));
        assert_eq!(found.personal_tags, ["FLOWING"]);
        assert_eq!(found.sound_tags, ["flute"]);
    }

    #[test]
    fn case_and_accents_do_not_matter() {
        let folders = [folder(1, "Été", None, false)];
        let sets = [set(1, "ETE dansant", None)];

        let found = find(&Contents {
            typed: "ete",
            ..contents(&folders, &sets)
        });

        assert_eq!(names(&found), ["Été", "ETE dansant"]);
    }

    #[test]
    fn a_name_starting_with_the_words_comes_before_one_with_them_later() {
        let sets = [set(1, "Last Friday", None), set(2, "Friday night", None)];

        let found = find(&Contents {
            typed: "friday",
            ..contents(&[], &sets)
        });

        assert_eq!(names(&found), ["Friday night", "Last Friday"]);
    }

    #[test]
    fn a_set_is_found_from_inside_another_folder() {
        let folders = [
            folder(1, "Gigs", None, false),
            folder(2, "Practice", None, false),
        ];
        let sets = [set(1, "Friday", Some(1))];

        let found = find(&Contents {
            open_folder: Some(curria::sets::FolderId(2)),
            typed: "friday",
            ..contents(&folders, &sets)
        });

        assert_eq!(names(&found), ["Friday"]);
    }

    #[test]
    fn words_that_match_nothing_find_nothing() {
        let sets = [set(1, "Friday", None)];

        let found = find(&Contents {
            typed: "xyz",
            ..contents(&[], &sets)
        });

        assert!(found.is_empty());
    }
}
