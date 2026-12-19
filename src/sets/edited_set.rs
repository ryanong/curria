//! A set being edited, with the earlier versions kept while the app is
//! open so each edit can be undone.

use anyhow::Result;

use crate::sets::set::Set;

#[derive(Debug, Clone)]
pub struct EditedSet {
    current: Set,
    earlier: Vec<Set>,
}

impl EditedSet {
    pub fn new(set: Set) -> Self {
        Self {
            current: set,
            earlier: Vec::new(),
        }
    }

    pub fn set(&self) -> &Set {
        &self.current
    }

    /// Apply one edit. A failed edit leaves the set and its history as
    /// they were.
    pub fn edit(&mut self, change: impl FnOnce(&mut Set) -> Result<()>) -> Result<()> {
        let mut changed = self.current.clone();
        change(&mut changed)?;
        let before = std::mem::replace(&mut self.current, changed);
        self.earlier.push(before);
        Ok(())
    }

    pub fn can_undo(&self) -> bool {
        !self.earlier.is_empty()
    }

    /// Put back the version before the last edit. Returns whether there was one.
    pub fn undo(&mut self) -> bool {
        let Some(before) = self.earlier.pop() else {
            return false;
        };
        self.current = before;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::TrackId;
    use crate::sets::set::{Place, SetId};

    const A: TrackId = TrackId(1);
    const B: TrackId = TrackId(2);
    const C: TrackId = TrackId(3);

    #[test]
    fn undoing_a_move_a_sort_and_a_removal_returns_each_earlier_set() {
        let mut set = Set::new(SetId(1), "Friday");
        set.place(A, Place::new(0, 0)).unwrap();
        set.place(B, Place::new(0, 1)).unwrap();
        set.place(C, Place::new(1, 0)).unwrap();
        let start = set.clone();
        let mut edited = EditedSet::new(set);
        edited.edit(|j| j.place(C, Place::new(0, 0))).unwrap();
        let after_move = edited.set().clone();
        edited
            .edit(|j| {
                j.sort_within_sections(|a, b| b.cmp(&a));
                Ok(())
            })
            .unwrap();
        let after_sort = edited.set().clone();
        edited.edit(|j| j.remove_section(0)).unwrap();

        edited.undo();
        assert_eq!(edited.set(), &after_sort);
        edited.undo();
        assert_eq!(edited.set(), &after_move);
        edited.undo();
        assert_eq!(edited.set(), &start);
        assert!(!edited.can_undo());
    }

    #[test]
    fn a_refused_edit_is_not_kept_for_undo() {
        let set = Set::new(SetId(1), "Friday");
        let mut edited = EditedSet::new(set);

        let refused = edited.edit(|j| j.place(A, Place::new(7, 0)));

        assert!(refused.is_err());
        assert!(!edited.can_undo());
    }
}
