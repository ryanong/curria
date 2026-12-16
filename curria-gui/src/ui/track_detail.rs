use curria::ListedTrack;
use curria::catalog::Label;
use gpui_kit::base::{StyledExt as _, h_flex, v_flex};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::{ActiveTheme as _, IndexPath};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, div, px,
};

use crate::state::LibraryState;

/// The fit choices offered when labelling; the first leaves the library's
/// default fit for a new label.
const FITS: [&str; 6] = ["Default fit", "5", "4", "3", "2", "1"];

/// The selected track's labels and predictions, and a control to label it.
pub struct TrackDetail {
    state: Entity<LibraryState>,
    label_input: Entity<InputState>,
    fit: Entity<SelectState<Vec<String>>>,
    _state_changes: Subscription,
}

impl TrackDetail {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let label_input = cx.new(|cx| InputState::new(window, cx).placeholder("Label"));
        let fit_choices = FITS.iter().map(|fit| fit.to_string()).collect();
        let fit = cx.new(|cx| SelectState::new(fit_choices, Some(IndexPath::default()), window, cx));
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self { state, label_input, fit, _state_changes: state_changes }
    }

    fn apply_label(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let label = self.label_input.read(cx).value().trim().to_string();
        if label.is_empty() {
            return;
        }
        let fit = self.fit.read(cx).selected_value().and_then(|fit| fit.parse::<u8>().ok());
        self.state.update(cx, |state, _| state.label_selected(label, fit));
        self.label_input.update(cx, |input, cx| input.set_value("", window, cx));
    }

    fn render_label_control(&self, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .gap_2()
            .child(div().flex_1().child(Input::new(&self.label_input)))
            .child(div().w(px(120.)).child(Select::new(&self.fit)))
            .child(
                Button::new("apply-label")
                    .primary()
                    .label("Label")
                    .on_click(cx.listener(|this, _, window, cx| this.apply_label(window, cx))),
            )
            .into_any_element()
    }
}

impl Render for TrackDetail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.state.read(cx).selected_track().cloned();
        let body = match &selected {
            Some(listed) => render_track(listed, cx),
            None => div()
                .text_color(cx.theme().muted_foreground)
                .child("Select a track to see its labels and predictions.")
                .into_any_element(),
        };
        v_flex()
            .gap_3()
            .p_2()
            .child(div().font_semibold().child("Track"))
            .child(body)
            .child(self.render_label_control(cx))
    }
}

fn render_track(listed: &ListedTrack, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let labels = listed.labels.iter().map(|label| render_label(listed, label, cx));
    let mut scores: Vec<_> = listed.scores.iter().collect();
    scores.sort_by(|a, b| b.1.score.total_cmp(&a.1.score));
    let scores = scores.into_iter().map(|(label, score)| {
        let provisional = if score.provisional { " · provisional" } else { "" };
        h_flex()
            .justify_between()
            .child(label.clone())
            .child(div().text_color(muted).child(format!("{:.0}%{provisional}", score.score * 100.0)))
    });

    v_flex()
        .gap_2()
        .child(div().text_lg().child(listed.track.display_title().to_string()))
        .child(div().text_color(muted).child(listed.track.tags.artist.clone().unwrap_or_default()))
        .child(div().font_semibold().child("Labels"))
        .children(labels)
        .child(div().font_semibold().child("Latest scores"))
        .children(scores)
        .into_any_element()
}

/// A provisional suggestion is shown apart from a ready model's verdict.
fn render_label(listed: &ListedTrack, label: &Label, cx: &App) -> impl IntoElement {
    let fit = label.fit.map_or("unrated".to_string(), |fit| format!("fit {}", fit.value()));
    let row = h_flex().justify_between().child(label.name.clone());
    if listed.is_provisional_suggestion(label) {
        row.text_color(cx.theme().muted_foreground).italic().child("provisional suggestion")
    } else {
        row.child(div().text_color(cx.theme().muted_foreground).child(fit))
    }
}
