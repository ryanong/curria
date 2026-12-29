use std::collections::HashMap;

use curria::SongTarget;
use curria::catalog::TrackId;
use curria::sets::SetId;

/// A place the sidebar opens. Sets and tags open like any other area.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Area {
    Library,
    NewSongs,
    Set(SetId),
    /// Every personal tag, and creating one.
    Tags,
    PersonalTag(String),
    /// The vocabulary of sounds, and saving one as a sound tag.
    Sounds,
    SoundTag(String),
    Sources,
    /// The listening models downloading, until they are all here.
    Models,
    /// Playlists, genres and sounds to bring in, after a library is first read.
    ImportReview,
    /// Preferences, backups and the app's version.
    Settings,
    /// The songs the user hid, opened from Settings.
    HiddenSongs,
}

impl Area {
    /// Where a song added on this screen goes, if it takes songs.
    pub fn song_target(&self) -> Option<SongTarget> {
        match self {
            Self::Set(set) => Some(SongTarget::Set(*set)),
            Self::PersonalTag(tag) => Some(SongTarget::PersonalTag(tag.clone())),
            Self::SoundTag(term) => Some(SongTarget::SoundTag(term.clone())),
            _ => None,
        }
    }

    pub fn name(&self) -> String {
        match self {
            Self::Library => "Library".into(),
            Self::NewSongs => "New songs".into(),
            Self::Set(_) => "Set".into(),
            Self::Tags => "Personal tags".into(),
            Self::Sounds => "Sound tags".into(),
            Self::PersonalTag(name) | Self::SoundTag(name) => name.clone(),
            Self::Sources => "Sources".into(),
            Self::Models => "Listening models".into(),
            Self::ImportReview => "Import".into(),
            Self::Settings => "Settings".into(),
            Self::HiddenSongs => "Hidden songs".into(),
        }
    }

    /// Whether the area is one tag, with its songs and suggestions on tabs.
    pub fn is_a_tag(&self) -> bool {
        matches!(self, Self::PersonalTag(_) | Self::SoundTag(_))
    }

    /// Whether the area lists songs, so the song details panel sits beside it.
    pub fn lists_songs(&self) -> bool {
        matches!(
            self,
            Self::Library | Self::NewSongs | Self::PersonalTag(_) | Self::SoundTag(_)
        )
    }
}

/// Which area is open, the song selected in each, and whether the sidebar is
/// collapsed to icons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Navigation {
    open: Area,
    selected: HashMap<Area, TrackId>,
    collapsed: bool,
}

impl Default for Navigation {
    fn default() -> Self {
        Self {
            open: Area::Library,
            selected: HashMap::new(),
            collapsed: false,
        }
    }
}

impl Navigation {
    pub fn open(&mut self, area: Area) {
        self.open = area;
    }

    pub fn current(&self) -> &Area {
        &self.open
    }

    pub fn is_open(&self, area: &Area) -> bool {
        &self.open == area
    }

    /// Select a song in the open area. It stays selected there while the
    /// user is elsewhere.
    pub fn select(&mut self, song: TrackId) {
        self.selected.insert(self.open.clone(), song);
    }

    pub fn deselect(&mut self) {
        self.selected.remove(&self.open);
    }

    /// Deselect a song that lists no longer show. Sets still do.
    pub fn leave_out(&mut self, song: TrackId) {
        self.selected
            .retain(|area, selected| *selected != song || matches!(area, Area::Set(_)));
    }

    pub fn selected(&self) -> Option<TrackId> {
        self.selected.get(&self.open).copied()
    }

    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    pub fn set_collapsed(&mut self, collapsed: bool) {
        self.collapsed = collapsed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_opens_on_library() {
        assert_eq!(Navigation::default().current(), &Area::Library);
    }

    #[test]
    fn opening_an_area_marks_it_alone() {
        let mut navigation = Navigation::default();

        navigation.open(Area::Set(SetId(3)));

        assert!(navigation.is_open(&Area::Set(SetId(3))));
        assert!(!navigation.is_open(&Area::Library));
    }

    #[test]
    fn returning_to_an_area_finds_its_song_still_selected() {
        let mut navigation = Navigation::default();
        navigation.select(TrackId(7));
        navigation.open(Area::PersonalTag("FLOWING".into()));
        navigation.select(TrackId(9));

        navigation.open(Area::Library);

        assert_eq!(navigation.selected(), Some(TrackId(7)));
    }

    #[test]
    fn the_sidebar_starts_expanded() {
        assert!(!Navigation::default().is_collapsed());
    }
}
