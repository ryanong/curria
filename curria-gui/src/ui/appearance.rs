use std::borrow::Cow;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, Result, px, rgb};

use crate::look::{
    self, ACCENT, BACKGROUND, BORDER, ON_ACCENT, RAISED, SELECTED, SURFACE, TEXT, TEXT_MUTED,
};

/// Give the toolkit's own controls the app's fonts and colours.
pub fn dress(cx: &mut App) -> Result<()> {
    load_fonts(cx)?;
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.font_family = look::font::BODY.into();
        theme.font_size = px(look::size::BODY);
        theme.radius = px(10.);
        colour_surfaces(theme);
        colour_controls(theme);
        colour_table(theme);
    });
    Ok(())
}

fn load_fonts(cx: &App) -> Result<()> {
    cx.text_system().add_fonts(vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/InstrumentSans-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/InstrumentSans-Medium.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/InstrumentSans-SemiBold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/BricolageGrotesque-Bold.ttf").as_slice()),
    ])
}

fn colour_surfaces(theme: &mut Theme) {
    theme.background = colour(BACKGROUND);
    theme.foreground = colour(TEXT);
    theme.muted = colour(RAISED);
    theme.muted_foreground = colour(TEXT_MUTED);
    theme.border = colour(BORDER);
    theme.popover = colour(SURFACE);
    theme.popover_foreground = colour(TEXT);
}

fn colour_controls(theme: &mut Theme) {
    theme.input = colour(BORDER);
    theme.caret = colour(ACCENT);
    theme.ring = colour(ACCENT);
    theme.primary = colour(ACCENT);
    theme.primary_foreground = colour(ON_ACCENT);
    theme.progress_bar = colour(ACCENT);
    theme.accent = colour(SELECTED);
    theme.accent_foreground = colour(TEXT);
}

fn colour_table(theme: &mut Theme) {
    theme.table = colour(BACKGROUND);
    theme.table_head = colour(BACKGROUND);
    theme.table_head_foreground = colour(TEXT_MUTED);
    theme.table_row_border = colour(RAISED);
    theme.table_hover = colour(SURFACE);
    theme.table_active = colour(RAISED);
    theme.table_active_border = colour(BORDER);
}

fn colour(value: look::Rgb) -> Hsla {
    rgb(value).into()
}
