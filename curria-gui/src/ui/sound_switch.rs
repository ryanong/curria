use curria::catalog::TrackId;
use gpui_kit::{AnyElement, App, Entity, IntoElement, SharedString, Styled as _, px};

use crate::look::{ACCENT, ON_ACCENT, RAISED, TEXT_MUTED};
use crate::state::LibraryState;
use crate::ui::controls::filled_button;

/// Turns the open sound tag off or on for one song.
pub fn sound_switch(
    state: &Entity<LibraryState>,
    song: TrackId,
    title: &str,
    cx: &App,
) -> AnyElement {
    let is_on = state.read(cx).sounds().has_sound(song);
    let (words, fill, ink) = if is_on {
        ("On", ACCENT, ON_ACCENT)
    } else {
        ("Off", RAISED, TEXT_MUTED)
    };
    let state = state.clone();
    filled_button(
        SharedString::from(format!("switch-{}", song.0)),
        words,
        fill,
        ink,
        cx,
    )
    .w(px(56.))
    .toggled(is_on)
    .accessibility_label(format!("Sound tag on {title}"))
    .on_click(move |_, _, cx| {
        state.update(cx, |state, cx| {
            state.switch_sound(song, !is_on);
            cx.notify();
        })
    })
    .into_any_element()
}
