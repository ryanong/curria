use gpui_kit::base::v_flex;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::{
    App, FontWeight, ParentElement as _, SharedString, Styled as _, div,
    prelude::FluentBuilder as _, px, rgb, transparent_black,
};

use crate::look::{self, BACKGROUND, BORDER, Rgb, SELECTED, TEXT, TEXT_MUTED};
use crate::state::Answer;
use crate::ui::controls::variant;

/// A tag on the New songs screen, with its key and the answer it stands at.
pub struct TagTile {
    pub tag: String,
    pub key: Option<char>,
    pub answer: Answer,
    pub height: f32,
    pub name_size: f32,
}

struct Colours {
    fill: Option<Rgb>,
    line: Rgb,
    ink: Rgb,
}

impl TagTile {
    pub fn render(self, cx: &App) -> Button {
        let Colours { fill, line, ink } = colours(self.answer);
        let fill = fill.map_or(transparent_black(), |fill| rgb(fill).into());
        let word = word(self.answer);
        Button::new(SharedString::from(format!("review-{}", self.tag)))
            .custom(variant(fill, ink, cx))
            .accessibility_label(format!("{}: {word}", self.tag))
            .relative()
            .w_full()
            .min_w_0()
            .h(px(self.height))
            .px_0()
            .rounded(px(14.))
            .bg(fill)
            .border_2()
            .border_color(rgb(line))
            .when(self.answer == Answer::Partly, |tile| tile.border_dashed())
            .children(self.key.map(|key| key_label(key, ink)))
            .child(name_and_answer(self.tag, self.name_size, word, ink))
    }
}

fn key_label(key: char, ink: Rgb) -> impl gpui_kit::IntoElement {
    div()
        .absolute()
        .top(px(4.))
        .left(px(8.))
        .text_size(px(look::size::SMALL))
        .line_height(px(17.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(ink))
        .child(key.to_string())
}

fn name_and_answer(
    tag: String,
    name_size: f32,
    word: &'static str,
    ink: Rgb,
) -> impl gpui_kit::IntoElement {
    v_flex()
        .w_full()
        .min_w_0()
        .items_center()
        .gap(px(2.))
        .text_color(rgb(ink))
        .child(
            div()
                .max_w_full()
                .truncate()
                .mt(px(10.))
                .font_family(look::font::DISPLAY)
                .font_weight(FontWeight::BOLD)
                .text_size(px(name_size))
                .line_height(px(name_size * 1.1))
                .child(tag),
        )
        .child(
            div()
                .text_size(px(look::size::SMALL))
                .line_height(px(18.))
                .font_weight(FontWeight::NORMAL)
                .child(word),
        )
}

fn word(answer: Answer) -> &'static str {
    match answer {
        Answer::Yes => "yes",
        Answer::Partly => "partly",
        Answer::No => "no",
    }
}

fn colours(answer: Answer) -> Colours {
    match answer {
        Answer::Yes => Colours {
            fill: Some(TEXT),
            line: TEXT,
            ink: BACKGROUND,
        },
        Answer::Partly => Colours {
            fill: Some(SELECTED),
            line: TEXT,
            ink: TEXT,
        },
        Answer::No => Colours {
            fill: None,
            line: BORDER,
            ink: TEXT_MUTED,
        },
    }
}
