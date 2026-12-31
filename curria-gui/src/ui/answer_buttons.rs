//! The answers for one song, as a row of buttons in a song list.

use std::rc::Rc;

use curria::catalog::TrackId;
use gpui_kit::component::button::Button;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{AnyElement, App, IntoElement, SharedString, Styled as _, px, rgb};

use crate::look::{
    self, ACCENT, BACKGROUND, ON_ACCENT, ON_PARTLY, PARTLY, RAISED, Rgb, TEXT, TEXT_SOFT,
};
use crate::state::{Answer, AnswerKey};
use crate::ui::controls::{filled_button, key_mark, keyed_button};

const LOW_HEIGHT: f32 = 34.0;

pub type OnAnswer = Rc<dyn Fn(TrackId, Answer, &mut App)>;

/// The answers a song can be given in a list, as buttons.
pub struct AnswerButtons<'a> {
    pub song: TrackId,
    pub title: &'a str,
    pub offered: &'a [Answer],
    /// The one filled in.
    pub given: Option<Answer>,
    /// The keys act on this song, so its buttons show them.
    pub shows_keys: bool,
    /// Its row is low, so the buttons leave a gap to those of the next.
    pub is_low: bool,
}

impl AnswerButtons<'_> {
    pub fn render(&self, on_answer: &OnAnswer, cx: &App) -> Vec<AnyElement> {
        self.offered
            .iter()
            .map(|&answer| {
                let (song, on_answer) = (self.song, on_answer.clone());
                self.button(answer, cx)
                    .on_click(move |_, _, cx| on_answer(song, answer, cx))
                    .into_any_element()
            })
            .collect()
    }

    fn button(&self, answer: Answer, cx: &App) -> Button {
        let word = word_for(answer);
        let chosen = self.given == Some(answer);
        let (fill, ink) = if chosen {
            colours_of(answer)
        } else {
            (RAISED, TEXT_SOFT)
        };
        let id = SharedString::from(format!("{word}-{}", self.song.0));
        let button = if self.shows_keys {
            let key = key_mark(AnswerKey::Answer(answer).mark()).text_color(rgb(ink));
            let words = [word.into_any_element(), key.into_any_element()];
            // Tighter, so the keys fit in the same column.
            keyed_button(id, words, rgb(fill).into(), ink, cx).px(px(5.))
        } else {
            filled_button(id, word, fill, ink, cx)
                .px(px(8.))
                .text_size(px(look::size::SMALL))
        };
        button
            .when(self.is_low, |button| button.h(px(LOW_HEIGHT)))
            .accessibility_label(format!("{word}, {}", self.title))
            .toggled(chosen)
    }
}

pub fn word_for(answer: Answer) -> &'static str {
    match answer {
        Answer::Yes => "Yes",
        Answer::Partly => "Partly",
        Answer::No => "No",
    }
}

fn colours_of(answer: Answer) -> (Rgb, Rgb) {
    match answer {
        Answer::Yes => (ACCENT, ON_ACCENT),
        Answer::Partly => (PARTLY, ON_PARTLY),
        Answer::No => (TEXT, BACKGROUND),
    }
}
