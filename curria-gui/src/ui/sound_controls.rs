//! Where the player's sound goes and how loud: a menu of the outputs, the same
//! choice as in Settings, and curria's own volume.

use curria::infra::config::Volume;
use gpui_kit::base::h_flex;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::{
    Anchor, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Styled as _, Subscription, TestSupportExt as _,
    Window, div, px, rgb, svg, transparent_black,
};

use crate::look::{TEXT, TEXT_SOFT};
use crate::state::{LibraryState, OutputChoice};
use crate::ui::assets::{SILENT, SPEAKER};
use crate::ui::controls::variant;

const OUTPUT_BUTTON: f32 = 36.0;
const SLIDER_WIDTH: f32 = 84.0;

pub struct SoundControls {
    state: Entity<LibraryState>,
    volume: Entity<SliderState>,
    /// The main window, which takes the keys back after a click or a drag.
    keys_go_back_to: FocusHandle,
    pressed: bool,
    choosing_output: bool,
    _subscriptions: Vec<Subscription>,
}

impl SoundControls {
    pub fn new(
        state: Entity<LibraryState>,
        keys_go_back_to: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let percent = state.read(cx).settings().volume().percent();
        let volume = cx.new(|_| {
            SliderState::new()
                .max(100.)
                .step(1.)
                .default_value(f32::from(percent))
        });
        let subscriptions = vec![
            cx.observe_in(&state, window, Self::show_volume),
            cx.subscribe_in(&volume, window, Self::on_volume),
        ];
        Self {
            state,
            volume,
            keys_go_back_to,
            pressed: false,
            choosing_output: false,
            _subscriptions: subscriptions,
        }
    }

    /// While its menu is open, the arrow keys are the menu's.
    pub fn is_choosing_output(&self) -> bool {
        self.choosing_output
    }

    /// The slider stands where the volume is, whoever changed it.
    fn show_volume(
        &mut self,
        state: Entity<LibraryState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let percent = f32::from(state.read(cx).settings().volume().percent());
        if self.volume.read(cx).value().end() != percent {
            self.volume
                .update(cx, |slider, cx| slider.set_value(percent, window, cx));
        }
        cx.notify();
    }

    fn on_volume(
        &mut self,
        _: &Entity<SliderState>,
        event: &SliderEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SliderEvent::Change(value) => {
                let volume = Volume::from(value.end().round() as i64);
                self.change(cx, |state| state.change_volume(volume));
            }
            SliderEvent::Release(_) => {
                if std::mem::take(&mut self.pressed) {
                    self.keys_go_back_to.focus(window, cx);
                }
                self.change(cx, LibraryState::keep_volume);
            }
        }
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    /// Closed, the main window decides again who hears the keys.
    fn output_menu_opened_or_closed(&mut self, open: bool, cx: &mut Context<Self>) {
        self.choosing_output = open;
        self.state.update(cx, |_, cx| cx.notify());
    }

    fn render_output_menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let settings = self.state.read(cx).settings();
        let icon = if settings.volume().is_silent() {
            SILENT
        } else {
            SPEAKER
        };
        let state = self.state.clone();
        let this = cx.entity().downgrade();
        Button::new("choose-output")
            .custom(variant(transparent_black(), TEXT, cx))
            .accessibility_label(format!("Sound output: {}", settings.chosen_output_words()))
            .flex_none()
            .size(px(OUTPUT_BUTTON))
            .p_0()
            .child(svg().path(icon).size(px(20.)).text_color(rgb(TEXT)))
            .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, window, cx| {
                state.read(cx).list_outputs();
                list_again_when_changed(&state, window, cx);
                fill(menu, &state, cx)
            })
            .on_open_change(move |open, _, cx| {
                let _ = this.update(cx, |this, cx| this.output_menu_opened_or_closed(*open, cx));
            })
    }
}

fn choices(state: &Entity<LibraryState>, cx: &App) -> Vec<OutputChoice> {
    state.read(cx).settings().output_choices()
}

/// The outputs asked for arrive after the menu opens. Listing again loses the
/// line reached, so only when they differ.
fn list_again_when_changed(
    state: &Entity<LibraryState>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) {
    let mut listed = choices(state, cx);
    cx.observe_in(state, window, move |menu, state, window, cx| {
        let now = choices(&state, cx);
        if now != listed {
            listed = now;
            menu.rebuild(window, cx, |menu, _, cx| fill(menu, &state, cx));
        }
    })
    .detach();
}

fn fill(menu: PopupMenu, state: &Entity<LibraryState>, cx: &App) -> PopupMenu {
    choices(state, cx)
        .into_iter()
        .fold(menu, |menu, choice| menu.item(output_item(choice, state)))
}

fn output_item(choice: OutputChoice, state: &Entity<LibraryState>) -> PopupMenuItem {
    let state = state.clone();
    let output = choice.output.clone();
    PopupMenuItem::new(choice.words().to_string())
        .checked(choice.is_chosen)
        .on_click(move |_, _, cx| {
            state.update(cx, |state, cx| {
                state.choose_output(output.clone());
                cx.notify();
            })
        })
}

impl Render for SoundControls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .flex_none()
            .gap(px(8.))
            .child(self.render_output_menu(cx))
            .child(
                div()
                    .id("volume")
                    .test_support()
                    .w(px(SLIDER_WIDTH))
                    .capture_any_mouse_down(cx.listener(|this, _, _, _| this.pressed = true))
                    .child(
                        Slider::new(&self.volume)
                            .accessibility_label("Volume")
                            .bg(rgb(TEXT_SOFT))
                            .text_color(rgb(TEXT)),
                    ),
            )
    }
}
