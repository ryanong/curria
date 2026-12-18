//! A journey being edited, with the earlier versions kept while the app is
//! open so each edit can be undone.

use anyhow::Result;

use crate::journeys::journey::Journey;

#[derive(Debug, Clone)]
pub struct EditedJourney {
    current: Journey,
    earlier: Vec<Journey>,
}

impl EditedJourney {
    pub fn new(journey: Journey) -> Self {
        Self {
            current: journey,
            earlier: Vec::new(),
        }
    }

    pub fn journey(&self) -> &Journey {
        &self.current
    }

    /// Apply one edit. A failed edit leaves the journey and its history as
    /// they were.
    pub fn edit(&mut self, change: impl FnOnce(&mut Journey) -> Result<()>) -> Result<()> {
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
    use crate::journeys::journey::{JourneyId, Place};

    const A: TrackId = TrackId(1);
    const B: TrackId = TrackId(2);
    const C: TrackId = TrackId(3);

    #[test]
    fn undoing_a_move_a_sort_and_a_removal_returns_each_earlier_journey() {
        let mut journey = Journey::new(JourneyId(1), "Friday");
        journey.place(A, Place::new(0, 0)).unwrap();
        journey.place(B, Place::new(0, 1)).unwrap();
        journey.place(C, Place::new(1, 0)).unwrap();
        let start = journey.clone();
        let mut edited = EditedJourney::new(journey);
        edited.edit(|j| j.place(C, Place::new(0, 0))).unwrap();
        let after_move = edited.journey().clone();
        edited
            .edit(|j| {
                j.sort_within_sections(|a, b| b.cmp(&a));
                Ok(())
            })
            .unwrap();
        let after_sort = edited.journey().clone();
        edited.edit(|j| j.remove_section(0)).unwrap();

        edited.undo();
        assert_eq!(edited.journey(), &after_sort);
        edited.undo();
        assert_eq!(edited.journey(), &after_move);
        edited.undo();
        assert_eq!(edited.journey(), &start);
        assert!(!edited.can_undo());
    }

    #[test]
    fn a_refused_edit_is_not_kept_for_undo() {
        let journey = Journey::new(JourneyId(1), "Friday");
        let mut edited = EditedJourney::new(journey);

        let refused = edited.edit(|j| j.place(A, Place::new(7, 0)));

        assert!(refused.is_err());
        assert!(!edited.can_undo());
    }
}
