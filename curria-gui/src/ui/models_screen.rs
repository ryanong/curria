use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px, rgb,
};

use crate::look::{self, ACCENT, ON_ACCENT, PAGE_MARGIN, RAISED, SURFACE, TEXT_MUTED};
use crate::state::{FileState, LibraryState, ModelFileRow};
use crate::ui::controls::{filled_button, progress_bar};
use crate::ui::words::headline;

/// The listening models downloading, a bar for each file, and Retry when the
/// download stops.
pub struct ModelsScreen {
    state: Entity<LibraryState>,
    _state_changes: Subscription,
}

impl ModelsScreen {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _state_changes: state_changes,
        }
    }

    fn render_failure(&self, reason: String, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        v_flex()
            .gap(px(16.))
            .items_start()
            .child(div().text_color(rgb(TEXT_MUTED)).child(reason))
            .child(
                filled_button("retry-models", "Retry", ACCENT, ON_ACCENT, cx)
                    .h(px(44.))
                    .px(px(20.))
                    .rounded(px(22.))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.update(cx, |state, cx| {
                            state.get_models();
                            cx.notify();
                        })
                    })),
            )
    }
}

fn render_file(file: &ModelFileRow) -> impl IntoElement + use<> {
    let ink = match file.state {
        FileState::Failed | FileState::Waiting => TEXT_MUTED,
        FileState::Downloading | FileState::Done => look::TEXT,
    };
    v_flex()
        .gap(px(8.))
        .py(px(14.))
        .border_b_1()
        .border_color(rgb(RAISED))
        .child(
            h_flex()
                .gap(px(16.))
                .justify_between()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(ink))
                        .child(file.name),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(TEXT_MUTED))
                        .child(file.detail()),
                ),
        )
        .child(progress_bar(file.fraction().unwrap_or(0.0)))
}

impl Render for ModelsScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let models = self.state.read(cx).models().clone();
        let failure = models.failure().map(str::to_string);
        div().id("models").size_full().overflow_y_scroll().child(
            v_flex()
                .max_w(px(720.))
                .px(px(PAGE_MARGIN))
                .pt(px(28.))
                .pb(px(40.))
                .gap(px(24.))
                .child(
                    v_flex()
                        .gap(px(8.))
                        .child(headline(
                            "Getting the listening models".into(),
                            look::size::TAG,
                        ))
                        .child(div().text_color(rgb(TEXT_MUTED)).child(
                            "Curria needs these to listen to your songs: about 1.5 GB, \
                             downloaded once. You can use your library meanwhile.",
                        )),
                )
                .children(failure.map(|reason| self.render_failure(reason, cx)))
                .child(
                    v_flex()
                        .px(px(24.))
                        .py(px(10.))
                        .rounded(px(18.))
                        .bg(rgb(SURFACE))
                        .children(models.files().iter().map(render_file)),
                ),
        )
    }
}
