use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, px, rgb,
};

use crate::look::{self, ACCENT, ON_ACCENT, PAGE_MARGIN, RAISED, SURFACE, TEXT_MUTED, TEXT_SOFT};
use crate::state::{Area, LibraryState, StepRow, StepState, counted};
use crate::ui::choose_home::ChooseHomePanel;
use crate::ui::controls::{filled_button, plain_button};
use crate::ui::job_bar::{JobBar, list_of_warnings};
use crate::ui::teaching_playlists::TeachingPlaylists;
use crate::ui::waiting_changes::WaitingChangesPanel;
use crate::ui::words::headline;

/// One update for everything, and what curria reads from and writes to the
/// user's own music library.
pub struct SourcesScreen {
    state: Entity<LibraryState>,
    job_bar: Entity<JobBar>,
    choose_home: Entity<ChooseHomePanel>,
    waiting_changes: Entity<WaitingChangesPanel>,
    teaching_playlists: Entity<TeachingPlaylists>,
    warnings_open: bool,
    _subscriptions: Vec<Subscription>,
}

impl SourcesScreen {
    pub fn new(
        state: Entity<LibraryState>,
        job_bar: Entity<JobBar>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.observe_window_activation(window, Self::look_again),
        ];
        Self {
            job_bar,
            choose_home: cx.new(|cx| ChooseHomePanel::new(state.clone(), cx)),
            waiting_changes: cx.new(|cx| WaitingChangesPanel::new(state.clone(), window, cx)),
            teaching_playlists: cx.new(|cx| TeachingPlaylists::new(state.clone(), cx)),
            state,
            warnings_open: false,
            _subscriptions: subscriptions,
        }
    }

    /// The user may be back from closing their DJ app, or changing a playlist.
    fn look_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.is_window_active() && self.state.read(cx).navigation().current() == Area::Sources
        {
            self.state.update(cx, |state, _| {
                state.refresh_playlists();
                state.refresh_sources();
            });
        }
    }

    fn render_update(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let job = state.running_job();
        let words = state.sources().headline(job);
        let steps = state.sources().steps(job);
        let failure = state.sources().failure().map(str::to_string);
        let action = if job.is_some() {
            self.job_bar.clone().into_any_element()
        } else {
            self.render_update_button(cx)
        };
        v_flex()
            .flex_grow(3.)
            .flex_shrink(1.)
            .flex_basis(px(440.))
            .min_w_0()
            .child(headline(words, look::size::SOURCES_HEADLINE))
            .child(
                div()
                    .mt(px(16.))
                    .mb(px(24.))
                    .max_w(px(540.))
                    .text_size(px(look::size::TITLE))
                    .text_color(rgb(TEXT_SOFT))
                    .child(
                        "When you add music or answer questions, one update does the rest. You \
                         can keep using Curria while it runs.",
                    ),
            )
            .children(failure.map(|reason| div().mb(px(16.)).child(reason)))
            .child(action)
            .children(self.render_past_warnings(cx))
            .child(
                v_flex()
                    .mt(px(32.))
                    .border_t_1()
                    .border_color(rgb(RAISED))
                    .children(steps.into_iter().map(render_step)),
            )
    }

    fn render_update_button(&self, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .child(
                filled_button("update-now", "Update now", ACCENT, ON_ACCENT, cx)
                    .h(px(56.))
                    .px(px(28.))
                    .rounded(px(14.))
                    .text_size(px(look::size::TITLE))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.update(cx, |state, cx| {
                            state.update_library();
                            cx.notify();
                        })
                    })),
            )
            .into_any_element()
    }

    /// What went wrong in the last update, until the next one starts.
    fn render_past_warnings(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let warnings = self.state.read(cx).sources().warnings().to_vec();
        if warnings.is_empty() {
            return None;
        }
        let words = format!("{} in the last update", counted(warnings.len(), "problem"));
        let button = plain_button("past-warnings", words, TEXT_MUTED, cx)
            .px_0()
            .on_click(cx.listener(|this, _, _, cx| {
                this.warnings_open = !this.warnings_open;
                cx.notify();
            }));
        Some(
            v_flex()
                .mt(px(12.))
                .items_start()
                .child(button)
                .children(self.warnings_open.then(|| list_of_warnings(&warnings))),
        )
    }

    fn render_library(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let needs_home = self.state.read(cx).sources().needs_home();
        let panel = v_flex()
            .flex_grow(2.)
            .flex_shrink(1.)
            .flex_basis(px(340.))
            .min_w_0()
            .gap(px(32.))
            .p(px(28.))
            .rounded(px(18.))
            .bg(rgb(SURFACE));
        if needs_home {
            panel.child(self.choose_home.clone())
        } else {
            panel
                .child(self.waiting_changes.clone())
                .child(self.teaching_playlists.clone())
        }
    }
}

fn render_step(step: StepRow) -> impl IntoElement {
    let ink = match step.state {
        StepState::Running => ACCENT,
        StepState::Failed | StepState::Stopped => TEXT_SOFT,
        StepState::Resting => TEXT_MUTED,
    };
    h_flex()
        .justify_between()
        .gap(px(24.))
        .py(px(16.))
        .border_b_1()
        .border_color(rgb(RAISED))
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .child(step.name),
        )
        .child(
            div()
                .min_w_0()
                .text_right()
                .text_color(rgb(ink))
                .child(step.detail),
        )
}

impl Render for SourcesScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().id("sources").size_full().overflow_y_scroll().child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_x(px(72.))
                .gap_y(px(32.))
                .px(px(PAGE_MARGIN))
                .pt(px(28.))
                .pb(px(40.))
                .child(self.render_update(cx))
                .child(self.render_library(cx)),
        )
    }
}
