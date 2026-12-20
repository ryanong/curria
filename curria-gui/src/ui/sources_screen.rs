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
    unreadable_open: bool,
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
            unreadable_open: false,
            _subscriptions: subscriptions,
        }
    }

    /// The user may be back from closing their DJ app, or changing a playlist.
    fn look_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.is_window_active() && self.state.read(cx).navigation().is_open(&Area::Sources) {
            self.state.update(cx, |state, _| {
                state.refresh_playlists();
                state.refresh_sources();
            });
        }
    }

    /// Where the music comes from: the home, the playlists that teach, and
    /// what could not be read.
    fn render_library(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let has_home = self.has_home(cx);
        let home = has_home.then(|| self.render_home(cx));
        let choose = (!has_home).then(|| self.choose_home.clone());
        v_flex()
            .flex_grow(2.)
            .flex_shrink(1.)
            .flex_basis(px(520.))
            .min_w_0()
            .child(section_title("Sources".into()))
            .child(div().mt(px(4.)).child(headline(
                "Where your music comes from".into(),
                look::size::TAG,
            )))
            .child(
                div()
                    .mt(px(8.))
                    .mb(px(24.))
                    .text_color(rgb(TEXT_SOFT))
                    .child("Curria reads your music library and writes tags back into each song’s genre."),
            )
            .children(choose)
            .children(home)
    }

    fn render_home(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let sources = self.state.read(cx).sources();
        let name = sources.home_name().unwrap_or("Your library");
        let summary = sources.home_summary().unwrap_or_default();
        v_flex()
            .child(section_title("Home library".into()))
            .child(
                v_flex()
                    .mt(px(8.))
                    .px(px(16.))
                    .py(px(14.))
                    .rounded(px(12.))
                    .bg(rgb(RAISED))
                    .child(div().font_weight(FontWeight::BOLD).child(name))
                    .child(
                        div()
                            .text_size(px(look::size::SMALL))
                            .text_color(rgb(TEXT_SOFT))
                            .child(summary),
                    ),
            )
            .child(self.render_review_button(cx))
            .child(div().mt(px(32.)).child(self.teaching_playlists.clone()))
            .children(self.render_unreadable(cx))
    }

    /// The one update for everything, and the changes waiting for an OK.
    fn render_update(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let job = state.running_job();
        let words = state.sources().headline(job);
        let failure = state.sources().failure().map(str::to_string);
        let has_home = self.has_home(cx);
        let action = (job.is_none() && has_home).then(|| self.render_update_button(cx));
        v_flex()
            .flex_grow(1.)
            .flex_shrink(1.)
            .flex_basis(px(380.))
            .min_w_0()
            .gap(px(24.))
            .p(px(24.))
            .rounded(px(18.))
            .bg(rgb(SURFACE))
            .child(
                v_flex()
                    .child(section_title("Updating".into()))
                    .child(
                        div()
                            .mt(px(4.))
                            .text_size(px(look::size::SECTION))
                            .font_weight(FontWeight::BOLD)
                            .child(words),
                    )
                    .children(failure.map(|reason| div().mt(px(8.)).child(reason))),
            )
            .children(has_home.then(|| self.render_steps(cx)))
            .children(action)
            .children(self.render_past_warnings(cx))
            .children(has_home.then(|| self.waiting_changes.clone()))
    }

    /// Songs the last update could not read, named once opened.
    fn render_unreadable(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let songs = self.state.read(cx).sources().unreadable();
        if songs.is_empty() {
            return None;
        }
        let words = format!("{} could not be read", counted(songs.len(), "song"));
        let button = plain_button("unreadable-songs", words, TEXT_MUTED, cx)
            .px_0()
            .on_click(cx.listener(|this, _, _, cx| {
                this.unreadable_open = !this.unreadable_open;
                cx.notify();
            }));
        Some(
            v_flex()
                .mt(px(12.))
                .items_start()
                .child(button)
                .children(self.unreadable_open.then(|| list_of_warnings(&songs))),
        )
    }

    fn render_review_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        h_flex().mt(px(12.)).child(
            plain_button(
                "review-import",
                "Import playlists and genres again",
                TEXT_MUTED,
                cx,
            )
            .px_0()
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.update(cx, |state, cx| {
                    state.open_import_review();
                    cx.notify();
                })
            })),
        )
    }

    fn has_home(&self, cx: &Context<Self>) -> bool {
        !self.state.read(cx).sources().needs_home()
    }

    /// The update's steps, with its progress and Cancel while it runs.
    fn render_steps(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let job = state.running_job();
        let steps = state.sources().steps(job);
        let title = match state.sources().home_name() {
            Some(home) if job.is_some() => format!("Updating {home}"),
            _ => "The update".to_string(),
        };
        v_flex()
            .child(section_title(title))
            .child(
                v_flex()
                    .mt(px(8.))
                    .border_t_1()
                    .border_color(rgb(RAISED))
                    .children(steps.into_iter().map(render_step)),
            )
            .children(
                job.is_some()
                    .then(|| div().mt(px(16.)).child(self.job_bar.clone())),
            )
    }

    fn render_update_button(&self, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .child(
                filled_button("update-now", "Update now", ACCENT, ON_ACCENT, cx)
                    .h(px(44.))
                    .px(px(20.))
                    .rounded(px(22.))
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
}

fn section_title(title: String) -> impl IntoElement {
    div()
        .text_size(px(look::size::SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_MUTED))
        .child(title.to_uppercase())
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
                .gap_x(px(32.))
                .gap_y(px(32.))
                .px(px(PAGE_MARGIN))
                .pt(px(28.))
                .pb(px(40.))
                .child(self.render_library(cx))
                .child(self.render_update(cx)),
        )
    }
}
