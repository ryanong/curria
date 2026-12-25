use std::time::Instant;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px, rgb,
};

use crate::look::{self, RAISED, TEXT, TEXT_MUTED};
use crate::state::{LibraryState, RunningJob, can_stop, counted, job_name, time_left_words};
use crate::ui::controls::{filled_button, plain_button, progress_bar};

/// How far the running job has got, with a way to stop it. Draws nothing while
/// no job runs.
pub struct JobBar {
    state: Entity<LibraryState>,
    warnings_open: bool,
    _state_changes: Subscription,
}

impl JobBar {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            warnings_open: false,
            _state_changes: state_changes,
        }
    }

    fn render_job(&self, job: &RunningJob, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let stopping = job.cancel.is_cancelled();
        let status = match job.fraction() {
            _ if stopping => "Stopping after the songs it is on…".to_string(),
            Some(fraction) => match job.time_left(Instant::now()) {
                Some(left) => format!(
                    "{}: {:.0}%, {}",
                    job_name(&job.kind),
                    fraction * 100.0,
                    time_left_words(left)
                ),
                None => format!("{}: {:.0}%", job_name(&job.kind), fraction * 100.0),
            },
            None => format!("{}…", job_name(&job.kind)),
        };
        let stop = (can_stop(&job.kind) && !stopping).then(|| {
            filled_button("stop-job", "Cancel", RAISED, TEXT, cx).on_click(cx.listener(
                |this, _, _, cx| {
                    this.state.read(cx).cancel_job();
                    cx.notify();
                },
            ))
        });
        v_flex()
            .gap(px(8.))
            .child(
                h_flex()
                    .gap(px(16.))
                    .min_h(px(44.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(status))
                            .children(job.note.clone().map(note)),
                    )
                    .children(self.render_warnings_button(job.warnings.len(), cx))
                    .children(stop),
            )
            .child(progress_bar(job.fraction().unwrap_or(0.0)))
            .children(self.warnings_open.then(|| list_of_warnings(&job.warnings)))
    }

    fn render_warnings_button(
        &self,
        warnings: usize,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        (warnings > 0).then(|| {
            plain_button(
                "job-warnings-button",
                counted(warnings, "problem"),
                TEXT_MUTED,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.warnings_open = !this.warnings_open;
                cx.notify();
            }))
        })
    }
}

fn note(note: String) -> impl IntoElement {
    div()
        .truncate()
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .child(note.trim().to_string())
}

pub fn list_of_warnings(warnings: &[String]) -> impl IntoElement + use<> {
    v_flex()
        .id("job-warnings")
        .max_h(px(160.))
        .overflow_y_scroll()
        .gap(px(4.))
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .children(warnings.iter().map(|warning| div().child(warning.clone())))
}

impl Render for JobBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let job = self.state.read(cx).running_job().cloned();
        div().children(job.map(|job| self.render_job(&job, cx)))
    }
}
