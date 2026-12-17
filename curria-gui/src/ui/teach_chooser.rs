use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Window, div, px, rgb,
};

use crate::look::{RAISED, TEXT, TEXT_MUTED};
use crate::state::LibraryState;
use crate::ui::controls::filled_button;

/// The tags, each starting a run of songs to teach it.
pub struct TeachChooser {
    state: Entity<LibraryState>,
    _state_changes: Subscription,
}

impl TeachChooser {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _state_changes: state_changes,
        }
    }

    fn tag_button(&self, tag: String, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        filled_button(
            SharedString::from(format!("teach-{tag}")),
            tag.clone(),
            RAISED,
            TEXT,
            cx,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.teach(tag.clone());
                cx.notify();
            })
        }))
    }
}

impl Render for TeachChooser {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tags = self.state.read(cx).tag_colours().names().to_vec();
        let hint = if tags.is_empty() {
            "Tag a song first, and you can teach that tag here."
        } else {
            "Choose a tag to teach it with up to ten quick answers."
        };
        let buttons: Vec<_> = tags
            .into_iter()
            .map(|tag| self.tag_button(tag, cx))
            .collect();
        v_flex()
            .p_2()
            .gap(px(14.))
            .child(div().text_color(rgb(TEXT_MUTED)).child(hint))
            .child(h_flex().flex_wrap().gap(px(6.)).children(buttons))
    }
}
