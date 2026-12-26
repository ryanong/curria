//! How set folders sit inside one another.

use crate::sets::folders::{FolderId, SetFolder};

/// Every folder, read together so each can be found among the others.
#[derive(Clone, Copy)]
pub struct FolderTree<'a> {
    folders: &'a [SetFolder],
}

impl<'a> FolderTree<'a> {
    pub fn new(folders: &'a [SetFolder]) -> Self {
        Self { folders }
    }

    pub fn find(&self, id: FolderId) -> Option<&'a SetFolder> {
        self.folders.iter().find(|folder| folder.id == id)
    }

    /// The folder `id` is in, if any.
    pub fn parent(&self, id: FolderId) -> Option<FolderId> {
        self.find(id)?.parent
    }

    /// The folders directly in `parent`, or outside any folder.
    pub fn children(
        &self,
        parent: Option<FolderId>,
    ) -> impl Iterator<Item = &'a SetFolder> + use<'a> {
        self.folders
            .iter()
            .filter(move |folder| folder.parent == parent)
    }

    /// `id` and every folder around it, outermost first. Stops at a folder
    /// already met, so a stored loop ends.
    pub fn lineage(&self, id: FolderId) -> Vec<&'a SetFolder> {
        let mut lineage: Vec<&SetFolder> = Vec::new();
        let mut next = self.find(id);
        while let Some(folder) = next {
            if lineage.iter().any(|met| met.id == folder.id) {
                break;
            }
            lineage.push(folder);
            next = folder.parent.and_then(|parent| self.find(parent));
        }
        lineage.reverse();
        lineage
    }

    /// "Gigs / 2026".
    pub fn path(&self, id: FolderId) -> String {
        let names: Vec<&str> = self
            .lineage(id)
            .iter()
            .map(|folder| folder.name.as_str())
            .collect();
        names.join(" / ")
    }

    /// Whether `folder` can go into `into`: not into itself or a folder
    /// inside it.
    pub fn can_hold(&self, into: Option<FolderId>, folder: FolderId) -> bool {
        into.is_none_or(|into| self.lineage(into).iter().all(|around| around.id != folder))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(id: i64, name: &str, parent: Option<i64>) -> SetFolder {
        SetFolder {
            id: FolderId(id),
            name: name.into(),
            parent: parent.map(FolderId),
            is_expanded: false,
        }
    }

    #[test]
    fn a_path_names_every_folder_around_it_outermost_first() {
        let folders = [folder(1, "Gigs", None), folder(2, "2026", Some(1))];

        assert_eq!(FolderTree::new(&folders).path(FolderId(2)), "Gigs / 2026");
    }

    #[test]
    fn a_stored_loop_of_folders_ends() {
        let folders = [folder(1, "Gigs", Some(2)), folder(2, "2026", Some(1))];

        assert_eq!(FolderTree::new(&folders).lineage(FolderId(1)).len(), 2);
    }
}
