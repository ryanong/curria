//! The sidebar: folders of sets, the one shown on its own, and finding by name.

mod contents;
mod find;

use curria::sets::{FolderId, FolderTree, SetEntry, SetFolder};

pub use contents::{Contents, ShelfRow, Shelved, SidebarView};
pub use find::{FoundNames, FoundSet, SidebarChoice};

use super::{Area, LibraryState};
use crate::workers::{FolderChange, QueryCommand, RequestId};

#[derive(Default)]
pub struct SidebarState {
    /// Every folder, by name.
    folders: Vec<SetFolder>,
    /// The folder shown on its own.
    open_folder: Option<FolderId>,
    /// The words in the find box.
    typed: String,
    /// The result ↑ and ↓ have reached.
    marked: Option<usize>,
    /// The latest change to the folders; answers to earlier ones are old.
    request: Option<RequestId>,
}

/// A place the "Move to folder" menu offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveTarget {
    /// The folder, or none for outside any.
    pub folder: Option<FolderId>,
    pub words: String,
    /// Where the item is now.
    pub is_here: bool,
}

impl LibraryState {
    pub fn sidebar_view(&self) -> SidebarView {
        Contents {
            folders: &self.sidebar.folders,
            sets: self.set.entries(),
            personal_tags: self.tag_colours.names(),
            sound_tags: &self.sounds.saved_terms(),
            open_folder: self.sidebar.open_folder,
            typed: &self.sidebar.typed,
        }
        .view()
    }

    pub fn set_folders(&self) -> &[SetFolder] {
        &self.sidebar.folders
    }

    pub(super) fn folder_path(&self, folder: FolderId) -> String {
        self.folder_tree().path(folder)
    }

    fn folder_tree(&self) -> FolderTree<'_> {
        FolderTree::new(&self.sidebar.folders)
    }

    /// Open what was chosen. Opening a folder leaves the open screen alone.
    pub fn choose_in_sidebar(&mut self, choice: SidebarChoice) {
        match choice {
            SidebarChoice::Area(area) => self.open_area(area),
            SidebarChoice::Folder(folder) => self.open_folder(folder),
        }
    }

    // ── A folder on its own ─────────────────────────────────────────────

    pub fn open_folder_id(&self) -> Option<FolderId> {
        self.sidebar.open_folder
    }

    pub fn open_folder(&mut self, folder: FolderId) {
        self.sidebar.open_folder = Some(folder);
        self.clear_sidebar_find();
    }

    /// Back: to the folder around the open one, or the whole sidebar.
    pub fn leave_folder(&mut self) {
        self.sidebar.open_folder = self
            .sidebar
            .open_folder
            .and_then(|folder| self.folder_tree().parent(folder));
    }

    // ── Changing folders ────────────────────────────────────────────────

    /// Show or hide a folder's contents under it, at once.
    pub fn expand_or_fold(&mut self, id: FolderId) {
        let Some(folder) = self.sidebar.folders.iter_mut().find(|f| f.id == id) else {
            return;
        };
        folder.is_expanded = !folder.is_expanded;
        let is_expanded = folder.is_expanded;
        self.arrange_sets(FolderChange::Expand {
            folder: id,
            is_expanded,
        });
    }

    /// Show what is in a folder, such as one a song is held over.
    pub fn expand_folder(&mut self, id: FolderId) {
        let is_closed = self
            .folder_tree()
            .find(id)
            .is_some_and(|folder| !folder.is_expanded);
        if is_closed {
            self.expand_or_fold(id);
        }
    }

    /// Make a folder where the user is: in the folder shown on its own, or
    /// outside any.
    pub fn create_folder(&mut self, name: &str) {
        self.arrange_sets(FolderChange::Create {
            name: name.into(),
            parent: self.sidebar.open_folder,
        });
    }

    pub fn rename_folder(&mut self, folder: FolderId, name: &str) {
        self.arrange_sets(FolderChange::Rename {
            folder,
            name: name.into(),
        });
    }

    /// Delete a folder; what is in it moves to the folder around it.
    pub fn delete_folder(&mut self, folder: FolderId) {
        if self.sidebar.open_folder == Some(folder) {
            self.leave_folder();
        }
        self.arrange_sets(FolderChange::Delete { folder });
    }

    // ── Moving ──────────────────────────────────────────────────────────

    /// The folder a set or folder is in.
    pub fn folder_around(&self, item: Shelved) -> Option<FolderId> {
        match item {
            Shelved::Folder(folder) => self.folder_tree().parent(folder),
            Shelved::Set(set) => self
                .set
                .entries()
                .iter()
                .find(|entry| entry.id == set)
                .and_then(|entry| entry.folder),
        }
    }

    /// Whether moving `item` there would change anything and is allowed.
    pub fn can_move(&self, item: Shelved, into: Option<FolderId>) -> bool {
        let allowed = match item {
            Shelved::Folder(folder) => self.folder_tree().can_hold(into, folder),
            Shelved::Set(_) => true,
        };
        allowed && self.folder_around(item) != into
    }

    pub fn move_in_sidebar(&mut self, item: Shelved, into: Option<FolderId>) {
        if !self.can_move(item, into) {
            return;
        }
        self.arrange_sets(match item {
            Shelved::Folder(folder) => FolderChange::MoveFolder { folder, into },
            Shelved::Set(set) => FolderChange::MoveSet { set, into },
        });
    }

    /// Whether `item` is in a folder it can leave for the one around it.
    pub fn can_move_up(&self, item: Shelved) -> bool {
        self.folder_around(item).is_some()
    }

    pub fn move_up_one_folder(&mut self, item: Shelved) {
        if let Some(folder) = self.folder_around(item) {
            let around = self.folder_tree().parent(folder);
            self.move_in_sidebar(item, around);
        }
    }

    /// Outside any folder, then every folder that can hold `item`, by path.
    pub fn move_targets(&self, item: Shelved) -> Vec<MoveTarget> {
        let here = self.folder_around(item);
        let tree = self.folder_tree();
        let mut folders: Vec<MoveTarget> = self
            .sidebar
            .folders
            .iter()
            .filter(|folder| match item {
                Shelved::Folder(moved) => tree.can_hold(Some(folder.id), moved),
                Shelved::Set(_) => true,
            })
            .map(|folder| MoveTarget {
                folder: Some(folder.id),
                words: tree.path(folder.id),
                is_here: here == Some(folder.id),
            })
            .collect();
        folders.sort_by_cached_key(|target| target.words.to_lowercase());
        let outside = MoveTarget {
            folder: None,
            words: "No folder".into(),
            is_here: here.is_none(),
        };
        std::iter::once(outside).chain(folders).collect()
    }

    fn arrange_sets(&mut self, change: FolderChange) {
        let request = self.take_request_id();
        self.sidebar.request = Some(request);
        self.queries
            .send(QueryCommand::ArrangeSets { request, change });
    }

    /// Read every set again, after the library changed one.
    pub(super) fn refresh_sets(&mut self) {
        let request = self.take_request_id();
        self.sidebar.request = Some(request);
        self.queries.send(QueryCommand::ListSets { request });
    }

    pub(super) fn sets_arranged(
        &mut self,
        request: RequestId,
        entries: Vec<SetEntry>,
        folders: Vec<SetFolder>,
    ) {
        if self.sidebar.request == Some(request) {
            self.names.fold_sets(&entries);
            self.set.receive_entries(entries);
            self.match_names();
            self.folders_read(folders);
        }
    }

    /// A folder shown on its own that has gone gives way to the whole sidebar.
    pub(super) fn folders_read(&mut self, folders: Vec<SetFolder>) {
        self.sidebar.folders = folders;
        let open = self.sidebar.open_folder;
        if open.is_some_and(|folder| self.folder_tree().find(folder).is_none()) {
            self.sidebar.open_folder = None;
        }
    }

    // ── Finding by name ─────────────────────────────────────────────────

    /// The words in the find box.
    pub fn sidebar_find(&self) -> &str {
        &self.sidebar.typed
    }

    pub fn find_in_sidebar(&mut self, typed: String) {
        if typed != self.sidebar.typed {
            self.sidebar.typed = typed;
            self.sidebar.marked = None;
        }
    }

    pub fn clear_sidebar_find(&mut self) {
        self.find_in_sidebar(String::new());
    }

    fn results(&self) -> Vec<SidebarChoice> {
        match self.sidebar_view() {
            SidebarView::Results(found) => found.choices(),
            _ => Vec::new(),
        }
    }

    /// The result ↑ and ↓ have reached.
    pub fn marked_result(&self) -> Option<SidebarChoice> {
        self.results().into_iter().nth(self.sidebar.marked?)
    }

    /// ↓ and ↑ in the find box: mark the result below or above, or the first.
    pub fn mark_result_beside(&mut self, later: bool) {
        let Some(last) = self.results().len().checked_sub(1) else {
            return;
        };
        self.sidebar.marked = Some(match self.sidebar.marked {
            Some(at) if later => (at + 1).min(last),
            Some(at) => at.saturating_sub(1),
            None => 0,
        });
    }

    /// Return in the find box: open the marked result, or the first.
    pub fn choose_marked_result(&mut self) {
        let first = || self.results().into_iter().next();
        if let Some(choice) = self.marked_result().or_else(first) {
            self.choose_in_sidebar(choice);
        }
    }
}
