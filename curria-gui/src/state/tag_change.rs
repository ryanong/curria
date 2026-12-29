//! Renaming or deleting a personal tag, asked for on its page or from the
//! sidebar, and finished on its page.

use super::{Area, LibraryState};

/// What the user is doing to the open personal tag.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum TagChange {
    #[default]
    None,
    Renaming(String),
    /// About to delete this tag, once the user confirms.
    Deleting(String),
}

impl LibraryState {
    pub fn tag_change(&self) -> &TagChange {
        &self.tag_change
    }

    /// Open the tag with its name ready to edit.
    pub fn start_renaming_tag(&mut self, tag: String) {
        self.open_area(Area::PersonalTag(tag.clone()));
        self.tag_change = TagChange::Renaming(tag);
    }

    /// Open the tag and ask whether to delete it.
    pub fn ask_to_delete_tag(&mut self, tag: String) {
        self.open_area(Area::PersonalTag(tag.clone()));
        self.tag_change = TagChange::Deleting(tag);
    }

    pub fn leave_tag_alone(&mut self) {
        self.tag_change = TagChange::None;
    }
}
