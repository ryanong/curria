//! The keys that answer a tag's suggestions, in a line above the songs, with
//! Undo as a button.

use gpui_kit::base::h_flex;
use gpui_kit::component::Disableable as _;
use gpui_kit::{
    App, Entity, IntoElement, ParentElement as _, Styled as _, px, rgb, transparent_black,
};

use crate::look::{self, TEXT_MUTED, TEXT_SOFT};
use crate::state::{AnswerKey, LibraryState};
use crate::ui::answer_buttons::word_for;
use crate::ui::controls::{key_mark, keyed_button};

pub fn render_answer_keys(state: &Entity<LibraryState>, cx: &App) -> impl IntoElement + use<> {
    let answers = state
        .read(cx)
        .answers_offered()
        .iter()
        .map(|&answer| (AnswerKey::Answer(answer), word_for(answer)));
    let others = [(AnswerKey::Skip, "Skip"), (AnswerKey::Clear, "Clear")];
    h_flex()
        .flex_none()
        .flex_wrap()
        .mt(px(4.))
        .gap_x(px(10.))
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .children(answers.chain(others).map(|(key, word)| {
            h_flex()
                .flex_none()
                .gap(px(4.))
                .child(key_mark(key.mark()))
                .child(word)
        }))
        .child(undo_button(state, cx))
}

fn undo_button(state: &Entity<LibraryState>, cx: &App) -> impl IntoElement + use<> {
    let can_undo = state.read(cx).can_undo_answer();
    let state = state.clone();
    let words = [
        key_mark(AnswerKey::Undo.mark()).into_any_element(),
        "Undo".into_any_element(),
    ];
    keyed_button("undo-answer", words, transparent_black(), TEXT_SOFT, cx)
        .h(px(28.))
        .px_0()
        .accessibility_label("Undo the latest answer")
        .disabled(!can_undo)
        .on_click(move |_, _, cx| {
            state.update(cx, |state, cx| {
                state.undo_answer();
                cx.notify();
            })
        })
}
