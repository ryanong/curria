use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::{
    AnyElement, App, Div, ElementId, FontWeight, Hsla, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, px, relative, rgb, svg, transparent_black,
};

use crate::look::{self, ACCENT, BACKGROUND, OUTLINE, Rgb, SELECTED, TEXT};
use crate::ui::assets::{PAUSE, PLAY};

const CONTROL_HEIGHT: f32 = 44.0;
const HOVER_OPACITY: f32 = 0.85;

/// A button filled with one colour, as tall as a finger needs.
pub fn filled_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    fill: Rgb,
    ink: Rgb,
    cx: &App,
) -> Button {
    worded(
        Button::new(id).custom(variant(rgb(fill).into(), ink, cx)),
        label,
    )
    .bg(rgb(fill))
}

pub fn plain_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    ink: Rgb,
    cx: &App,
) -> Button {
    worded(
        Button::new(id).custom(variant(transparent_black(), ink, cx)),
        label,
    )
}

pub fn outlined_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    plain_button(id, label, TEXT, cx)
        .border_1()
        .border_color(rgb(OUTLINE))
}

/// A small button that shows the key that does the same.
pub fn keyed_button(
    id: impl Into<ElementId>,
    words: [AnyElement; 2],
    fill: Hsla,
    ink: Rgb,
    cx: &App,
) -> Button {
    shaped(Button::new(id).custom(variant(fill, ink, cx)))
        .bg(fill)
        .text_size(px(look::size::SMALL))
        .child(div().flex().items_center().gap(px(4.)).children(words))
}

/// The round button that plays or pauses a song.
pub struct PlayButton {
    pub playing: bool,
    pub diameter: f32,
    pub icon: f32,
    pub fill: Rgb,
    pub ink: Rgb,
}

impl PlayButton {
    pub fn render(self, id: impl Into<ElementId>, song: &str, cx: &App) -> Button {
        let (icon, action) = if self.playing {
            (PAUSE, "Pause")
        } else {
            (PLAY, "Play")
        };
        Button::new(id)
            .custom(variant(rgb(self.fill).into(), self.ink, cx))
            .accessibility_label(format!("{action} {song}"))
            .bg(rgb(self.fill))
            .size(px(self.diameter))
            .p_0()
            .rounded(px(self.diameter / 2.0))
            .child(
                svg()
                    .path(icon)
                    .size(px(self.icon))
                    .text_color(rgb(self.ink)),
            )
    }
}

/// The key that does what the words beside it say.
pub fn key_mark(key: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_size(px(11.))
        .font_weight(FontWeight::NORMAL)
        .text_color(rgb(OUTLINE))
        .child(key.into())
}

/// How much of something is done, from 0 to 1.
pub fn progress_bar(filled: f32) -> impl IntoElement {
    div()
        .w_full()
        .h(px(12.))
        .rounded(px(6.))
        .overflow_hidden()
        .bg(rgb(SELECTED))
        .child(
            div()
                .h_full()
                .w(relative(filled))
                .rounded(px(6.))
                .bg(rgb(ACCENT)),
        )
}

fn worded(button: Button, label: impl Into<SharedString>) -> Button {
    shaped(button.label(label))
}

fn shaped(button: Button) -> Button {
    button
        .large()
        .h(px(CONTROL_HEIGHT))
        .px(px(16.))
        .rounded(px(10.))
        .text_size(px(look::size::BODY))
        .font_weight(FontWeight::SEMIBOLD)
}

/// The toolkit fades a custom colour until it is hovered, so callers that want
/// the colour itself also set it as the background.
pub fn variant(fill: Hsla, ink: Rgb, cx: &App) -> ButtonCustomVariant {
    let hover = if fill.is_transparent() {
        rgb(BACKGROUND).into()
    } else {
        fill.opacity(HOVER_OPACITY)
    };
    ButtonCustomVariant::new(cx)
        .color(fill)
        .foreground(rgb(ink).into())
        .hover(hover)
        .active(hover)
}
