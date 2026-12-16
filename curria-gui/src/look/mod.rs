mod intensity_colour;
mod shape;
mod tag_palette;

pub use intensity_colour::{INTENSITY_FROM, INTENSITY_TO, intensity_colour};
pub use shape::{Column, columns};
pub use tag_palette::tag_colour;

pub type Rgb = u32;

pub const BACKGROUND: Rgb = 0x0d1615;
pub const SURFACE: Rgb = 0x172623;
pub const RAISED: Rgb = 0x1f2d2a;
pub const SELECTED: Rgb = 0x27403a;
pub const BORDER: Rgb = 0x35504a;
pub const OUTLINE: Rgb = 0x7f968f;
pub const TEXT: Rgb = 0xeef4f1;
pub const TEXT_SOFT: Rgb = 0xd3dfda;
pub const TEXT_MUTED: Rgb = 0xa3b6b0;
pub const ACCENT: Rgb = 0xf3c650;
pub const ON_ACCENT: Rgb = 0x1c1603;
pub const PARTLY: Rgb = 0x5a4d1c;
pub const ON_PARTLY: Rgb = 0xffeeb8;

pub mod size {
    pub const CAPTION: f32 = 12.0;
    pub const SMALL: f32 = 14.0;
    pub const BODY: f32 = 16.0;
    pub const TITLE: f32 = 18.0;
    pub const BRAND: f32 = 24.0;
    pub const SEARCH: f32 = 46.0;
}

pub mod font {
    pub const BODY: &str = "Instrument Sans";
    pub const DISPLAY: &str = "Bricolage Grotesque";
}

pub const PAGE_MARGIN: f32 = 32.0;

pub const SMALLEST_WINDOW: (f32, f32) = (960.0, 600.0);
