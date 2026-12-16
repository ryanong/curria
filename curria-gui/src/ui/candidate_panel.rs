use gpui_kit::base::{StyledExt as _, h_flex, v_flex};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px,
};

use crate::state::LibraryState;

/// Works through the tracks suggested for one label, one at a time.
pub struct CandidatePanel {
    state: Entity<LibraryState>,
    label: Entity<SelectState<Vec<String>>>,
    shown_labels: Vec<String>,
    _state_changes: Subscription,
}

impl CandidatePanel {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let label = cx.new(|cx| SelectState::new(Vec::new(), None, window, cx));
        let state_changes = cx.observe_in(&state, window, Self::on_state_change);
        Self { state, label, shown_labels: Vec::new(), _state_changes: state_changes }
    }

    fn on_state_change(&mut self, state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) {
        let labels = state.read(cx).tracks().label_names();
        if labels != self.shown_labels {
            self.label.update(cx, |select, cx| select.set_items(labels.clone(), window, cx));
            self.shown_labels = labels;
        }
        cx.notify();
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        let Some(label) = self.label.read(cx).selected_value().cloned() else { return };
        self.state.update(cx, |state, _| state.work_through_candidates(label));
    }

    fn render_current(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let queue = state.queue();
        let (label, loading, remaining) =
            (queue.label().map(str::to_string), queue.is_loading(), queue.remaining());
        let candidate = state.current_candidate().cloned();
        let muted = cx.theme().muted_foreground;
        let Some(label) = label else {
            return div().text_color(muted).child("Choose a label to review its suggested tracks.");
        };
        if loading {
            return div().text_color(muted).child("Finding candidates…");
        }
        let Some(candidate) = candidate else {
            return div().text_color(muted).child(format!("No more candidates for '{label}'."));
        };

        div().child(
            v_flex()
                .gap_2()
                .child(div().text_color(muted).child(format!("{remaining} left for '{label}'")))
                .child(div().text_lg().child(candidate.track.display_title().to_string()))
                .child(div().text_color(muted).child(candidate.track.tags.artist.clone().unwrap_or_default()))
                .child(
                    h_flex()
                        .gap_2()
                        .child(Button::new("accept").primary().label("Belongs").on_click(
                            cx.listener(|this, _, _, cx| this.state.update(cx, |state, _| state.accept_candidate())),
                        ))
                        .child(Button::new("reject").label("Doesn't belong").on_click(
                            cx.listener(|this, _, _, cx| this.state.update(cx, |state, _| state.reject_candidate())),
                        ))
                        .child(Button::new("skip").ghost().label("Skip").on_click(
                            cx.listener(|this, _, _, cx| this.state.update(cx, |state, _| state.skip_candidate())),
                        )),
                ),
        )
    }
}

impl Render for CandidatePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .p_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(div().font_semibold().child("Review suggestions"))
            .child(
                h_flex()
                    .gap_2()
                    .child(div().w(px(200.)).child(Select::new(&self.label).placeholder("Label")))
                    .child(
                        Button::new("start-review")
                            .label("Start")
                            .on_click(cx.listener(|this, _, _, cx| this.start(cx))),
                    ),
            )
            .child(self.render_current(cx))
    }
}
