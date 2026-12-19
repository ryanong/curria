#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Area {
    Library,
    NewSongs,
    Tags,
    Sounds,
    Sources,
}

impl Area {
    pub const ALL: [Area; 5] = [
        Self::Library,
        Self::NewSongs,
        Self::Tags,
        Self::Sounds,
        Self::Sources,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Library => "Library",
            Self::NewSongs => "New songs",
            Self::Tags => "Personal tags",
            Self::Sounds => "Sound tags",
            Self::Sources => "Sources",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Navigation {
    open: Area,
}

impl Default for Navigation {
    fn default() -> Self {
        Self {
            open: Area::Library,
        }
    }
}

impl Navigation {
    pub fn open(&mut self, area: Area) {
        self.open = area;
    }

    pub fn current(&self) -> Area {
        self.open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_opens_on_library() {
        assert_eq!(Navigation::default().current(), Area::Library);
    }

    #[test]
    fn opening_an_area_makes_it_the_current_one() {
        let mut navigation = Navigation::default();

        navigation.open(Area::Sources);

        assert_eq!(navigation.current(), Area::Sources);
    }
}
