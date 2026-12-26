//! What the sidebar lists: everything, one folder on its own, or what the
//! typed words find.

use curria::sets::{FolderId, FolderTree, SetEntry, SetFolder, SetId};

use super::find::{FoundNames, find};

/// A set or a folder, as either can be moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shelved {
    Folder(FolderId),
    Set(SetId),
}

/// One set or folder in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShelfRow {
    pub item: Shelved,
    pub name: String,
    /// How many expanded folders it is shown under.
    pub depth: usize,
    /// A folder whose contents follow it.
    pub is_expanded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarView {
    Everything {
        sets: Vec<ShelfRow>,
        personal_tags: Vec<String>,
        sound_tags: Vec<String>,
    },
    Folder {
        folder: SetFolder,
        rows: Vec<ShelfRow>,
    },
    Results(FoundNames),
}

/// All the sidebar can list, and what the user has it showing.
#[derive(Clone, Copy)]
pub struct Contents<'a> {
    /// By name.
    pub folders: &'a [SetFolder],
    /// Oldest first.
    pub sets: &'a [SetEntry],
    pub personal_tags: &'a [String],
    pub sound_tags: &'a [String],
    pub open_folder: Option<FolderId>,
    pub typed: &'a str,
}

impl Contents<'_> {
    pub fn view(&self) -> SidebarView {
        if !self.typed.trim().is_empty() {
            return SidebarView::Results(find(self));
        }
        let open = self.open_folder.and_then(|id| self.tree().find(id));
        match open {
            Some(folder) => SidebarView::Folder {
                folder: folder.clone(),
                rows: self.rows_in(Some(folder.id)),
            },
            None => SidebarView::Everything {
                sets: self.rows_in(None),
                personal_tags: self.personal_tags.to_vec(),
                sound_tags: self.sound_tags.to_vec(),
            },
        }
    }

    pub(super) fn tree(&self) -> FolderTree<'_> {
        FolderTree::new(self.folders)
    }

    fn rows_in(&self, folder: Option<FolderId>) -> Vec<ShelfRow> {
        let mut rows = Vec::new();
        let mut drawn: Vec<FolderId> = folder.into_iter().collect();
        self.add_rows(folder, 0, &mut drawn, &mut rows);
        rows
    }

    /// Folders, each followed by its contents when expanded, then sets. A
    /// folder already drawn is left out, so a stored loop ends.
    fn add_rows(
        &self,
        parent: Option<FolderId>,
        depth: usize,
        drawn: &mut Vec<FolderId>,
        rows: &mut Vec<ShelfRow>,
    ) {
        for folder in self.tree().children(parent) {
            if drawn.contains(&folder.id) {
                continue;
            }
            drawn.push(folder.id);
            rows.push(ShelfRow {
                item: Shelved::Folder(folder.id),
                name: folder.name.clone(),
                depth,
                is_expanded: folder.is_expanded,
            });
            if folder.is_expanded {
                self.add_rows(Some(folder.id), depth + 1, drawn, rows);
            }
        }
        let sets = self.sets.iter().filter(|set| set.folder == parent);
        rows.extend(sets.map(|set| ShelfRow {
            item: Shelved::Set(set.id),
            name: set.name.clone(),
            depth,
            is_expanded: false,
        }));
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn folder(id: i64, name: &str, parent: Option<i64>, is_expanded: bool) -> SetFolder {
        SetFolder {
            id: FolderId(id),
            name: name.into(),
            parent: parent.map(FolderId),
            is_expanded,
        }
    }

    pub fn set(id: i64, name: &str, folder: Option<i64>) -> SetEntry {
        SetEntry {
            id: SetId(id),
            name: name.into(),
            folder: folder.map(FolderId),
            song_count: 0,
            length_secs: 0.0,
            songs: Vec::new(),
        }
    }

    pub fn contents<'a>(folders: &'a [SetFolder], sets: &'a [SetEntry]) -> Contents<'a> {
        Contents {
            folders,
            sets,
            personal_tags: &[],
            sound_tags: &[],
            open_folder: None,
            typed: "",
        }
    }

    fn names_and_depths(rows: &[ShelfRow]) -> Vec<(&str, usize)> {
        rows.iter()
            .map(|row| (row.name.as_str(), row.depth))
            .collect()
    }

    #[test]
    fn folders_come_before_sets_and_sets_stay_oldest_first() {
        let folders = [
            folder(1, "Gigs", None, false),
            folder(2, "Practice", None, false),
        ];
        let sets = [
            set(1, "Wave", None),
            set(2, "Friday", Some(1)),
            set(3, "Anew", None),
        ];

        let SidebarView::Everything { sets: rows, .. } = contents(&folders, &sets).view() else {
            panic!("everything expected");
        };

        assert_eq!(
            names_and_depths(&rows),
            [("Gigs", 0), ("Practice", 0), ("Wave", 0), ("Anew", 0)]
        );
    }

    #[test]
    fn an_expanded_folder_is_followed_by_its_contents_indented() {
        let folders = [
            folder(2, "2026", Some(1), true),
            folder(1, "Gigs", None, true),
        ];
        let sets = [
            set(1, "Wave", None),
            set(2, "Friday", Some(2)),
            set(3, "Party", Some(1)),
        ];

        let SidebarView::Everything { sets: rows, .. } = contents(&folders, &sets).view() else {
            panic!("everything expected");
        };

        assert_eq!(
            names_and_depths(&rows),
            [
                ("Gigs", 0),
                ("2026", 1),
                ("Friday", 2),
                ("Party", 1),
                ("Wave", 0)
            ]
        );
    }

    #[test]
    fn a_folder_on_its_own_lists_only_what_is_in_it() {
        let folders = [
            folder(2, "2026", Some(1), false),
            folder(1, "Gigs", None, false),
        ];
        let sets = [
            set(1, "Wave", None),
            set(2, "Friday", Some(2)),
            set(3, "Party", Some(1)),
        ];
        let gigs = Contents {
            open_folder: Some(FolderId(1)),
            ..contents(&folders, &sets)
        };

        let SidebarView::Folder { folder, rows } = gigs.view() else {
            panic!("a folder expected");
        };

        assert_eq!(folder.name, "Gigs");
        assert_eq!(names_and_depths(&rows), [("2026", 0), ("Party", 0)]);
    }

    #[test]
    fn with_no_folders_everything_is_listed_as_before() {
        let sets = [set(1, "Wave", None), set(2, "Friday", None)];
        let everything = Contents {
            personal_tags: &["FLOWING".to_string()],
            sound_tags: &["piano".to_string()],
            ..contents(&[], &sets)
        };

        let SidebarView::Everything {
            sets,
            personal_tags,
            sound_tags,
        } = everything.view()
        else {
            panic!("everything expected");
        };

        assert_eq!(names_and_depths(&sets), [("Wave", 0), ("Friday", 0)]);
        assert_eq!(
            (personal_tags, sound_tags),
            (vec!["FLOWING".into()], vec!["piano".into()])
        );
    }

    #[test]
    fn a_stored_loop_of_folders_is_drawn_once() {
        let folders = [
            folder(1, "Gigs", Some(2), true),
            folder(2, "2026", Some(1), true),
        ];
        let gigs = Contents {
            open_folder: Some(FolderId(1)),
            ..contents(&folders, &[])
        };

        let SidebarView::Folder { rows, .. } = gigs.view() else {
            panic!("a folder expected");
        };

        assert_eq!(names_and_depths(&rows), [("2026", 0)]);
    }
}
