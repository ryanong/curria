//! What a song list says when it has no songs.

use gpui_kit::base::v_flex;
use gpui_kit::{App, Entity, IntoElement, ParentElement as _, Styled as _, div, px, rgb};

use crate::look::TEXT_MUTED;
use crate::state::LibraryState;
use crate::ui::controls::outlined_button;

/// With filters to blame, a button clears them.
pub fn nothing_listed(state: &Entity<LibraryState>, cx: &App) -> impl IntoElement + use<> {
    let now = state.read(cx);
    let clear = now.filters_hide_every_song().then(|| {
        let state = state.clone();
        outlined_button("show-every-song", "Clear the filters", cx).on_click(move |_, _, cx| {
            state.update(cx, |state, cx| {
                state.clear_filters();
                cx.notify();
            })
        })
    });
    v_flex()
        .w_full()
        .py(px(16.))
        .gap(px(12.))
        .items_start()
        .text_color(rgb(TEXT_MUTED))
        .child(div().child(now.nothing_listed()))
        .children(clear)
}
