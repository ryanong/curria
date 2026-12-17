use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

pub const PLAY: &str = "curria/play.svg";
pub const PAUSE: &str = "curria/pause.svg";

/// The app's own icons, and the toolkit's for everything else.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match path {
            PLAY => Ok(Some(Cow::Borrowed(include_bytes!(
                "../../assets/icons/play.svg"
            )))),
            PAUSE => Ok(Some(Cow::Borrowed(include_bytes!(
                "../../assets/icons/pause.svg"
            )))),
            _ => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}
