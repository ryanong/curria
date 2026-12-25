use curria::infra::readiness_setting::ReadinessSetting;
use curria::modeling::readiness::ReadinessBar;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px, rgb,
};

use crate::look::{TEXT_MUTED, TEXT_SOFT};
use crate::state::LibraryState;
use crate::ui::controls::plain_button;

const PROBLEM: crate::look::Rgb = 0xffb59c;

/// One input per value of the readiness bar, saved on Enter or on leaving it.
pub struct ReadinessFields {
    state: Entity<LibraryState>,
    fields: Vec<Field>,
    _subscriptions: Vec<Subscription>,
}

struct Field {
    setting: ReadinessSetting,
    input: Entity<InputState>,
    refusal: Option<String>,
}

impl ReadinessFields {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fields: Vec<Field> = ReadinessSetting::ALL
            .into_iter()
            .map(|setting| Field {
                setting,
                input: cx.new(|cx| InputState::new(window, cx)),
                refusal: None,
            })
            .collect();
        let mut subscriptions: Vec<Subscription> = fields
            .iter()
            .enumerate()
            .map(|(index, field)| {
                cx.subscribe_in(&field.input, window, move |this, _, event, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                        this.save(index, window, cx);
                    }
                })
            })
            .collect();
        subscriptions.push(cx.observe(&state, |_, _, cx| cx.notify()));
        let mut this = Self {
            state,
            fields,
            _subscriptions: subscriptions,
        };
        this.show_saved(window, cx);
        this
    }

    /// Put each saved value, or its default, in its input.
    pub fn show_saved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for index in 0..self.fields.len() {
            self.show_saved_one(index, window, cx);
        }
    }

    fn save(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let field = &self.fields[index];
        let (setting, typed) = (field.setting, field.input.read(cx).value().to_string());
        let saved = self
            .state
            .update(cx, |state, _| state.save_readiness(setting, &typed));
        self.fields[index].refusal = saved.err();
        if self.fields[index].refusal.is_none() {
            self.show_saved_one(index, window, cx);
        }
        cx.notify();
    }

    fn reset(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let setting = self.fields[index].setting;
        self.state
            .update(cx, |state, _| state.reset_readiness(setting));
        self.show_saved_one(index, window, cx);
    }

    fn show_saved_one(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let config = self.state.read(cx).settings().config().readiness.clone();
        let field = &mut self.fields[index];
        let value = field
            .setting
            .configured(&config)
            .unwrap_or_else(|| default_of(field.setting));
        field.refusal = None;
        field.input.update(cx, |input, cx| {
            input.set_value(trim_number(value), window, cx)
        });
    }

    fn render_field(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let field = &self.fields[index];
        let (label, unit) = words_for(field.setting);
        let reset = plain_button(("reset-readiness", index), "Default", TEXT_MUTED, cx)
            .on_click(cx.listener(move |this, _, window, cx| this.reset(index, window, cx)));
        v_flex()
            .gap(px(4.))
            .child(
                h_flex()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(TEXT_SOFT))
                            .child(label),
                    )
                    .child(div().w(px(96.)).child(Input::new(&field.input)))
                    .child(div().w(px(56.)).text_color(rgb(TEXT_MUTED)).child(unit))
                    .child(reset),
            )
            .children(field.refusal.clone().map(|reason| {
                div()
                    .text_color(rgb(PROBLEM))
                    .child(format!("{label} {reason}."))
            }))
    }
}

impl Render for ReadinessFields {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<_> = (0..self.fields.len())
            .map(|index| self.render_field(index, cx))
            .collect();
        v_flex().gap(px(10.)).children(rows)
    }
}

/// The label and unit, in the config file's units.
fn words_for(setting: ReadinessSetting) -> (&'static str, &'static str) {
    match setting {
        ReadinessSetting::AccuracyMargin => ("Margin over chance", "points"),
        ReadinessSetting::MinPrecision => ("Least precision", "%"),
        ReadinessSetting::MinExamples => ("Least examples", "songs"),
        ReadinessSetting::SeparabilityFloor => ("Least separability", "0 to 1"),
    }
}

/// The built-in default, in the config file's units.
fn default_of(setting: ReadinessSetting) -> f64 {
    let bar = ReadinessBar::default();
    match setting {
        ReadinessSetting::AccuracyMargin => bar.accuracy_margin * 100.0,
        ReadinessSetting::MinPrecision => bar.min_precision * 100.0,
        ReadinessSetting::MinExamples => bar.min_examples as f64,
        ReadinessSetting::SeparabilityFloor => bar.separability_floor,
    }
}

/// `50`, not `50.0`; `0.55` as it is.
fn trim_number(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_numbers_show_no_decimals() {
        assert_eq!(trim_number(50.0), "50");
        assert_eq!(trim_number(0.55), "0.55");
        assert_eq!(trim_number(0.5), "0.5");
    }
}
