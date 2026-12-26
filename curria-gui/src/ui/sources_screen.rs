use curria::ReadCounts;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, px, rgb,
};

use crate::look::{self, ACCENT, ON_ACCENT, PAGE_MARGIN, RAISED, SURFACE, TEXT_MUTED, TEXT_SOFT};
use crate::state::{Area, LibraryState, StepRow, StepState, counted, with_thousands};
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
    unclear_open: bool,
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
            waiting_changes: cx.new(|cx| WaitingChangesPanel::new(state.clone(), cx)),
            teaching_playlists: cx.new(|cx| TeachingPlaylists::new(state.clone(), cx)),
            state,
            warnings_open: false,
            unreadable_open: false,
            unclear_open: false,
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
        let choosing = self.state.read(cx).sources().is_choosing_home();
        let home = (!choosing).then(|| self.render_home(cx));
        let choose = choosing.then(|| self.render_choosing(cx));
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

    /// The choice of home; when one is being changed, what changing it does
    /// and a way back.
    fn render_choosing(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let changing = self.state.read(cx).sources().is_changing_home();
        let note = changing.then(|| {
            div().mb(px(16.)).text_color(rgb(TEXT_SOFT)).child(
                "Playlists in your current library stop teaching their tags. \
                 Your tags and answers are kept.",
            )
        });
        let cancel = changing.then(|| {
            plain_button("keep-home", "Keep the current library", TEXT_MUTED, cx)
                .px_0()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.update(cx, |state, cx| {
                        state.stop_changing_home();
                        cx.notify();
                    })
                }))
        });
        v_flex()
            .items_start()
            .children(note)
            .child(self.choose_home.clone())
            .children(cancel)
    }

    /// The home library's card, the playlists that teach and what could not
    /// be read.
    fn render_home(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let has_home = self.has_home(cx);
        v_flex()
            .gap(px(12.))
            .children(has_home.then(|| section_title("Home library".into())))
            .children(has_home.then(|| self.render_home_card(cx)))
            .children(has_home.then(|| div().mt(px(32.)).child(self.teaching_playlists.clone())))
            .children(self.render_unreadable(cx))
            .children(self.render_unclear_matches(cx))
    }

    /// `R  Rekordbox  1,011 songs · read 2026-12-20   12 new`.
    fn render_home_card(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let sources = state.sources();
        let name = sources.home_name().unwrap_or("Your library");
        let letter = name.chars().next().unwrap_or('·').to_string();
        let summary = sources.home_summary().unwrap_or_default();
        let waiting = state.new_songs().waiting();
        let badge = (waiting > 0).then(|| {
            div()
                .flex_none()
                .px(px(10.))
                .py(px(4.))
                .rounded(px(12.))
                .bg(rgb(ACCENT))
                .text_color(rgb(ON_ACCENT))
                .text_size(px(look::size::SMALL))
                .font_weight(FontWeight::BOLD)
                .child(format!("{} new", with_thousands(waiting)))
        });
        h_flex()
            .gap(px(14.))
            .px(px(16.))
            .py(px(14.))
            .rounded(px(12.))
            .bg(rgb(RAISED))
            .child(
                div()
                    .flex_none()
                    .size(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(10.))
                    .bg(rgb(SURFACE))
                    .font_weight(FontWeight::BOLD)
                    .child(letter),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::BOLD).child(name))
                    .child(
                        div()
                            .text_size(px(look::size::SMALL))
                            .text_color(rgb(TEXT_SOFT))
                            .child(summary),
                    ),
            )
            .children(badge)
    }

    /// The side panel: the update while it runs or changes wait, the home
    /// library's details otherwise.
    fn render_side(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let shows_update = state.sources().shows_update(state.running_job());
        if shows_update || !self.has_home(cx) {
            return self.render_update(cx).into_any_element();
        }
        self.render_home_details(cx).into_any_element()
    }

    fn render_home_details(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let sources = state.sources();
        let name = sources.home_name().unwrap_or("Your library");
        let location = sources.home_location().unwrap_or_default();
        let read = match sources.standing().and_then(|s| s.home_read_on.clone()) {
            Some(day) => format!("{location} · last read {day}"),
            None => format!("{location} · not read yet"),
        };
        let found = sources
            .standing()
            .and_then(|standing| standing.last_read)
            .map(render_found);
        let blocked = sources.approvals().blocked_by().map(str::to_string);
        let waiting = state.new_songs().waiting();
        let review_new = (waiting > 0).then(|| {
            plain_button(
                "review-new-songs",
                format!("Review the {} →", counted(waiting, "new song")),
                TEXT_SOFT,
                cx,
            )
            .px_0()
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.update(cx, |state, cx| {
                    state.open_area(Area::NewSongs);
                    cx.notify();
                })
            }))
        });
        v_flex()
            .flex_grow(1.)
            .flex_shrink(1.)
            .flex_basis(px(380.))
            .min_w_0()
            .gap(px(20.))
            .p(px(24.))
            .rounded(px(18.))
            .bg(rgb(SURFACE))
            .child(
                v_flex()
                    .child(section_title("Home library".into()))
                    .child(
                        div()
                            .mt(px(4.))
                            .text_size(px(look::size::SECTION))
                            .font_weight(FontWeight::BOLD)
                            .child(name),
                    )
                    .child(
                        div()
                            .mt(px(4.))
                            .text_size(px(look::size::SMALL))
                            .text_color(rgb(TEXT_MUTED))
                            .child(read),
                    ),
            )
            .children(found)
            .children(blocked.map(|reason| div().text_color(rgb(ACCENT)).child(reason)))
            .child(self.render_update_button(cx))
            .children(review_new.map(|button| h_flex().child(button)))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(24.))
                    .child(
                        plain_button("change-home", "Change home library", TEXT_MUTED, cx)
                            .px_0()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.update(cx, |state, cx| {
                                    state.start_changing_home();
                                    cx.notify();
                                })
                            })),
                    )
                    .child(self.render_review_button(cx)),
            )
            .children(self.render_past_warnings(cx))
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

    fn render_unclear_matches(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let pairs = self.state.read(cx).sources().unclear_matches();
        if pairs.is_empty() {
            return None;
        }
        let words = format!(
            "{} may be another version of a song you had",
            counted(pairs.len(), "new song")
        );
        let button = plain_button("unclear-matches", words, TEXT_MUTED, cx)
            .px_0()
            .on_click(cx.listener(|this, _, _, cx| {
                this.unclear_open = !this.unclear_open;
                cx.notify();
            }));
        Some(
            v_flex()
                .mt(px(12.))
                .items_start()
                .child(button)
                .children(self.unclear_open.then(|| list_of_warnings(&pairs))),
        )
    }

    fn render_review_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        plain_button("review-import", "Import again", TEXT_MUTED, cx)
            .px_0()
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.update(cx, |state, cx| {
                    state.open_import_review();
                    cx.notify();
                })
            }))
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

/// What the last read found: new songs, tags changed and songs removed.
fn render_found(found: ReadCounts) -> impl IntoElement {
    let counts = [
        ("New songs", found.new_songs),
        ("Tags changed", found.retagged),
        ("Removed", found.removed),
    ];
    h_flex()
        .mt(px(12.))
        .gap(px(10.))
        .children(counts.map(|(words, count)| {
            v_flex()
                .flex_1()
                .p(px(12.))
                .rounded(px(10.))
                .bg(rgb(SURFACE))
                .child(
                    div()
                        .text_size(px(look::size::CAPTION))
                        .text_color(rgb(TEXT_MUTED))
                        .child(words),
                )
                .child(
                    div()
                        .text_size(px(look::size::SECTION))
                        .font_weight(FontWeight::BOLD)
                        .child(with_thousands(count)),
                )
        }))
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
                .child(self.render_side(cx)),
        )
    }
}
