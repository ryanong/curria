//! Yes, Partly and No for one song, as a row of buttons in a song list.

use std::rc::Rc;

use curria::catalog::TrackId;
use gpui_kit::{AnyElement, App, IntoElement, SharedString, Styled as _, px};

use crate::look::{
    self, ACCENT, BACKGROUND, ON_ACCENT, ON_PARTLY, PARTLY, RAISED, Rgb, TEXT, TEXT_SOFT,
};
use crate::state::Answer;
use crate::ui::controls::filled_button;

const ANSWERS: [(&str, Answer, Rgb, Rgb); 3] = [
    ("Yes", Answer::Yes, ACCENT, ON_ACCENT),
    ("Partly", Answer::Partly, PARTLY, ON_PARTLY),
    ("No", Answer::No, TEXT, BACKGROUND),
];

pub type OnAnswer = Rc<dyn Fn(TrackId, Answer, &mut App)>;

/// The three answers for `song`, the one `given` filled in.
pub fn answer_buttons(
    song: TrackId,
    title: &str,
    given: Option<Answer>,
    on_answer: &OnAnswer,
    cx: &App,
) -> Vec<AnyElement> {
    ANSWERS
        .into_iter()
        .map(|(word, answer, fill, ink)| {
            let chosen = given == Some(answer);
            let (fill, ink) = if chosen {
                (fill, ink)
            } else {
                (RAISED, TEXT_SOFT)
            };
            let on_answer = on_answer.clone();
            filled_button(
                SharedString::from(format!("{word}-{}", song.0)),
                word,
                fill,
                ink,
                cx,
            )
            .px(px(8.))
            .text_size(px(look::size::SMALL))
            .accessibility_label(format!("{word}, {title}"))
            .toggled(chosen)
            .on_click(move |_, _, cx| on_answer(song, answer, cx))
            .into_any_element()
        })
        .collect()
}
