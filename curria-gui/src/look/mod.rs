mod intensity_colour;
mod shape;
mod soft_edge;
mod tag_palette;

pub use intensity_colour::intensity_colour;
pub use shape::{Slice, slice_at};
pub use soft_edge::SoftEdge;
pub use tag_palette::tag_colour;

pub type Rgb = u32;

pub const BACKGROUND: Rgb = 0x0d1615;
/// Beside the page, such as the lists on the teach screen.
pub const ASIDE: Rgb = 0x121e1c;
pub const SURFACE: Rgb = 0x172623;
pub const RAISED: Rgb = 0x1f2d2a;
pub const SELECTED: Rgb = 0x27403a;
pub const BORDER: Rgb = 0x35504a;
pub const OUTLINE: Rgb = 0x7f968f;
pub const TEXT: Rgb = 0xeef4f1;
pub const TEXT_SOFT: Rgb = 0xd3dfda;
pub const TEXT_MUTED: Rgb = 0xa3b6b0;
pub const ACCENT: Rgb = 0xf3c650;
/// The mark of a confirmed song.
pub const CONFIRMED: Rgb = 0x3fb5a8;
pub const ON_ACCENT: Rgb = 0x1c1603;
/// Words about something the user has to put right.
pub const PROBLEM: Rgb = 0xffb59c;
pub const PARTLY: Rgb = 0x5a4d1c;
pub const ON_PARTLY: Rgb = 0xffeeb8;
pub const PARTLY_WORD: Rgb = 0xe6d592;

/// The key under each answer, quieter than the answer itself.

pub mod size {
    pub const CAPTION: f32 = 12.0;
    pub const SMALL: f32 = 14.0;
    pub const BODY: f32 = 16.0;
    pub const TITLE: f32 = 18.0;
    pub const SECTION: f32 = 20.0;
    pub const BRAND: f32 = 24.0;
    pub const SEARCH: f32 = 46.0;
    pub const ARTIST: f32 = 22.0;
    pub const TAG: f32 = 40.0;
    pub const TAG_LARGE: f32 = 56.0;
    pub const TAG_NAME_INPUT: f32 = 44.0;
    pub const DESCRIPTION: f32 = 22.0;
    pub const SOURCES_HEADLINE: f32 = 64.0;
    pub const HEADLINE: f32 = 72.0;
}

/// A song's title on the teach screen: smaller the longer it is, so it fits.
pub fn title_size(title: &str) -> f32 {
    match title.chars().count() {
        0..18 => 92.0,
        18..34 => 68.0,
        _ => 52.0,
    }
}

/// A song's title on the New songs screen, which has tags below it.
pub fn new_song_title_size(title: &str) -> f32 {
    match title.chars().count() {
        0..14 => 84.0,
        14..24 => 64.0,
        _ => 50.0,
    }
}

pub mod font {
    pub const BODY: &str = "Instrument Sans";
    pub const DISPLAY: &str = "Bricolage Grotesque";
}

pub const PAGE_MARGIN: f32 = 32.0;

/// In a window lower than this, pages with songs give up room to them.
pub const LOW_WINDOW: f32 = 700.0;

pub const SMALLEST_WINDOW: (f32, f32) = (960.0, 600.0);
