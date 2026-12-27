//! A set: an ordered set of songs in named sections, built by the user.
//!
//! A plain value. Every edit either applies whole or fails and leaves the
//! set as it was, so the state layer can keep earlier copies for undo.

use anyhow::{Result, bail};
use std::cmp::Ordering;
use std::collections::HashSet;

use crate::catalog::TrackId;

/// A set's identity: the `sets.id` primary key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SetId(pub i64);

/// Where a song goes: before the song now at `index` of `section`, or at the
/// end when `index` is the section's length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub section: usize,
    pub index: usize,
}

impl Place {
    pub fn new(section: usize, index: usize) -> Self {
        Self { section, index }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub songs: Vec<TrackId>,
}

impl Section {
    fn named(name: &str) -> Self {
        Self {
            name: name.to_string(),
            songs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Set {
    pub id: SetId,
    pub name: String,
    sections: Vec<Section>,
}

/// The sections a new set starts with.
const FIRST_SECTIONS: [&str; 3] = ["Beginning", "Middle", "End"];

impl Set {
    /// A new, empty set with the first sections.
    pub fn new(id: SetId, name: &str) -> Self {
        let sections = FIRST_SECTIONS.iter().map(|n| Section::named(n)).collect();
        Self::with_sections(id, name, sections)
    }

    /// A set as it was stored. Panics if it has no section.
    pub fn with_sections(id: SetId, name: &str, sections: Vec<Section>) -> Self {
        assert!(!sections.is_empty(), "A set needs a section");
        Self {
            id,
            name: name.to_string(),
            sections,
        }
    }

    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// Every song, in order.
    pub fn songs(&self) -> impl Iterator<Item = TrackId> + '_ {
        self.sections.iter().flat_map(|s| s.songs.iter().copied())
    }

    pub fn contains(&self, song: TrackId) -> bool {
        self.place_of(song).is_some()
    }

    pub fn place_of(&self, song: TrackId) -> Option<Place> {
        self.sections.iter().enumerate().find_map(|(section, s)| {
            let index = s.songs.iter().position(|&t| t == song)?;
            Some(Place::new(section, index))
        })
    }

    pub fn rename(&mut self, name: &str) -> Result<()> {
        self.name = required_name(name, "set")?;
        Ok(())
    }

    // ── Songs ───────────────────────────────────────────────────────────

    /// Put `song` at `place`. A song already in the set moves there,
    /// so it never appears twice. `place` is read before the song leaves.
    pub fn place(&mut self, song: TrackId, place: Place) -> Result<()> {
        self.check_place(place)?;
        let target = self.place_after_leaving(song, place);
        self.remove(song);
        self.sections[target.section]
            .songs
            .insert(target.index, song);
        Ok(())
    }

    /// Put `song` after the last one. Returns whether it did: a song the set
    /// has already stays where it is.
    pub fn add_at_end(&mut self, song: TrackId) -> bool {
        if self.contains(song) {
            return false;
        }
        let last = self.sections.last_mut().expect("a set has a section");
        last.songs.push(song);
        true
    }

    /// Take `song` out unless it was moved since the set was as in `earlier`.
    /// Returns whether it was taken out.
    pub fn remove_unless_moved(&mut self, song: TrackId, earlier: &Set) -> bool {
        self.holds_as_in(earlier, song) && self.remove(song)
    }

    /// Whether `song` is in the same section and between the same songs, of
    /// those both sets have. Its index may differ, as others come and go.
    fn holds_as_in(&self, earlier: &Set, song: TrackId) -> bool {
        let (Some(place), Some(place_before)) = (self.place_of(song), earlier.place_of(song))
        else {
            return false;
        };
        let section = &self.sections[place.section].name;
        let section_before = &earlier.sections[place_before.section].name;
        section == section_before
            && self.shared_songs_ahead_of(song, earlier)
                == earlier.shared_songs_ahead_of(song, self)
    }

    fn shared_songs_ahead_of(&self, song: TrackId, other: &Set) -> HashSet<TrackId> {
        self.songs()
            .take_while(|&ahead| ahead != song)
            .filter(|&ahead| other.contains(ahead))
            .collect()
    }

    /// Move `song` one place earlier or later, crossing into the next section
    /// at either end of its own. At either end of the set it stays.
    pub fn nudge(&mut self, song: TrackId, later: bool) -> Result<()> {
        let Some(from) = self.place_of(song) else {
            bail!("Song {song} is not in the set");
        };
        match self.neighbouring_place(from, later) {
            Some(place) => self.place(song, place),
            None => Ok(()),
        }
    }

    /// Move the section holding `song` one place earlier or later.
    pub fn nudge_section_of(&mut self, song: TrackId, later: bool) -> Result<()> {
        let Some(from) = self.place_of(song) else {
            bail!("Song {song} is not in the set");
        };
        let to = if later {
            from.section + 1
        } else {
            from.section.wrapping_sub(1)
        };
        if to >= self.sections.len() {
            return Ok(());
        }
        self.move_section(from.section, to)
    }

    /// The place, as `place` reads it, one step from `from`.
    fn neighbouring_place(&self, from: Place, later: bool) -> Option<Place> {
        let length = self.sections[from.section].songs.len();
        match (later, from.index) {
            (true, index) if index + 1 < length => Some(Place::new(from.section, index + 2)),
            (true, _) if from.section + 1 < self.sections.len() => {
                Some(Place::new(from.section + 1, 0))
            }
            (false, index) if index > 0 => Some(Place::new(from.section, index - 1)),
            (false, _) if from.section > 0 => {
                let before = from.section - 1;
                Some(Place::new(before, self.sections[before].songs.len()))
            }
            _ => None,
        }
    }

    /// The song before or after `song` in the whole set.
    pub fn song_beside(&self, song: TrackId, later: bool) -> Option<TrackId> {
        let songs: Vec<_> = self.songs().collect();
        let index = songs.iter().position(|&s| s == song)?;
        let beside = if later {
            index + 1
        } else {
            index.checked_sub(1)?
        };
        songs.get(beside).copied()
    }

    /// Take `song` out. Returns whether it was there.
    pub fn remove(&mut self, song: TrackId) -> bool {
        let Some(place) = self.place_of(song) else {
            return false;
        };
        self.sections[place.section].songs.remove(place.index);
        true
    }

    /// Order each section's songs by `compare`; no song changes section.
    pub fn sort_within_sections(&mut self, mut compare: impl FnMut(TrackId, TrackId) -> Ordering) {
        for section in &mut self.sections {
            section.songs.sort_by(|&a, &b| compare(a, b));
        }
    }

    fn check_place(&self, place: Place) -> Result<()> {
        let Some(section) = self.sections.get(place.section) else {
            bail!("The set has no section {}", place.section);
        };
        if place.index > section.songs.len() {
            bail!("Section '{}' has no place {}", section.name, place.index);
        }
        Ok(())
    }

    /// Where `place` lands once `song` has left an earlier spot in its section.
    fn place_after_leaving(&self, song: TrackId, place: Place) -> Place {
        match self.place_of(song) {
            Some(from) if from.section == place.section && from.index < place.index => {
                Place::new(place.section, place.index - 1)
            }
            _ => place,
        }
    }

    // ── Sections ────────────────────────────────────────────────────────

    /// Add an empty section before the one now at `index`, or at the end.
    pub fn add_section(&mut self, name: &str, index: usize) -> Result<()> {
        if index > self.sections.len() {
            bail!("The set has no place {index} for a section");
        }
        let name = required_name(name, "section")?;
        self.sections.insert(index, Section::named(&name));
        Ok(())
    }

    pub fn rename_section(&mut self, index: usize, name: &str) -> Result<()> {
        let name = required_name(name, "section")?;
        self.section_mut(index)?.name = name;
        Ok(())
    }

    /// Move the section at `from` so that it ends up at `to`.
    pub fn move_section(&mut self, from: usize, to: usize) -> Result<()> {
        self.section_mut(from)?;
        if to >= self.sections.len() {
            bail!("The set has no section {to}");
        }
        let section = self.sections.remove(from);
        self.sections.insert(to, section);
        Ok(())
    }

    /// Remove a section, keeping its songs in order: they join the end of the
    /// section before it, or the start of the next when it is the first.
    pub fn remove_section(&mut self, index: usize) -> Result<()> {
        self.section_mut(index)?;
        if self.sections.len() == 1 {
            bail!("A set keeps at least one section");
        }
        let removed = self.sections.remove(index);
        match index.checked_sub(1) {
            Some(before) => self.sections[before].songs.extend(removed.songs),
            None => {
                self.sections[0].songs.splice(0..0, removed.songs);
            }
        }
        Ok(())
    }

    fn section_mut(&mut self, index: usize) -> Result<&mut Section> {
        match self.sections.get_mut(index) {
            Some(section) => Ok(section),
            None => bail!("The set has no section {index}"),
        }
    }
}

pub(super) fn required_name(name: &str, what: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        bail!("A {what} needs a name");
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests;
