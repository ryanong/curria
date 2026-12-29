use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

pub const PLAY: &str = "curria/play.svg";
pub const PAUSE: &str = "curria/pause.svg";
pub const LIBRARY: &str = "curria/library.svg";
pub const NEW: &str = "curria/new.svg";
pub const SOURCES: &str = "curria/sources.svg";
pub const SETTINGS: &str = "curria/settings.svg";
pub const PANEL: &str = "curria/panel.svg";
pub const SOUND: &str = "curria/sound.svg";
pub const SET: &str = "curria/set.svg";
pub const DOWNLOAD: &str = "curria/download.svg";
pub const NEW_FOLDER: &str = "curria/new_folder.svg";
pub const SPEAKER: &str = "curria/speaker.svg";
pub const SILENT: &str = "curria/silent.svg";
// The toolkit's own.
pub const FOLDER: &str = "icons/folder.svg";
pub const FOLDED: &str = "icons/chevron-right.svg";
pub const UNFOLDED: &str = "icons/chevron-down.svg";
pub const BACK: &str = "icons/arrow-left.svg";
pub const SEARCH: &str = "icons/search.svg";

const ICONS: &[(&str, &[u8])] = &[
    (PLAY, include_bytes!("../../assets/icons/play.svg")),
    (PAUSE, include_bytes!("../../assets/icons/pause.svg")),
    (LIBRARY, include_bytes!("../../assets/icons/library.svg")),
    (NEW, include_bytes!("../../assets/icons/new.svg")),
    (SOURCES, include_bytes!("../../assets/icons/sources.svg")),
    (SETTINGS, include_bytes!("../../assets/icons/settings.svg")),
    (PANEL, include_bytes!("../../assets/icons/panel.svg")),
    (SOUND, include_bytes!("../../assets/icons/sound.svg")),
    (SET, include_bytes!("../../assets/icons/set.svg")),
    (SPEAKER, include_bytes!("../../assets/icons/speaker.svg")),
    (SILENT, include_bytes!("../../assets/icons/silent.svg")),
    (DOWNLOAD, include_bytes!("../../assets/icons/download.svg")),
    (
        NEW_FOLDER,
        include_bytes!("../../assets/icons/new_folder.svg"),
    ),
];

/// The app's own icons, and the toolkit's for everything else.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match ICONS.iter().find(|(name, _)| *name == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(bytes))),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}
