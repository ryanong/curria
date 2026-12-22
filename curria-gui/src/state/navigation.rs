use std::collections::HashMap;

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
}

impl Area {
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
        }
    }

    /// Whether the area lists songs, so the song details panel sits beside it.
    pub fn lists_songs(&self) -> bool {
        matches!(
            self,
            Self::Library | Self::NewSongs | Self::PersonalTag(_) | Self::SoundTag(_)
        )
    }
}

/// The sidebar's destinations, top to bottom.
pub fn sidebar_order(
    sets: impl IntoIterator<Item = SetId>,
    personal_tags: impl IntoIterator<Item = String>,
    sound_tags: impl IntoIterator<Item = String>,
) -> Vec<Area> {
    [Area::Library, Area::NewSongs]
        .into_iter()
        .chain(sets.into_iter().map(Area::Set))
        .chain(personal_tags.into_iter().map(Area::PersonalTag))
        .chain(sound_tags.into_iter().map(Area::SoundTag))
        .chain([Area::Sources, Area::Settings])
        .collect()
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
    fn the_sidebar_lists_sets_then_personal_tags_then_sound_tags_then_sources_and_settings() {
        let order = sidebar_order([SetId(1)], ["FLOWING".to_string()], ["piano".to_string()]);

        assert_eq!(
            order,
            vec![
                Area::Library,
                Area::NewSongs,
                Area::Set(SetId(1)),
                Area::PersonalTag("FLOWING".into()),
                Area::SoundTag("piano".into()),
                Area::Sources,
                Area::Settings,
            ]
        );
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
