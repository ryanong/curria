use gpui_kit::base::{Disableable as _, h_flex, v_flex};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px,
};

use curria::Check;

use crate::state::{Learning, LibraryState, RunningJob, job_name};
use crate::workers::JobKind;

/// The jobs a user can start, in pipeline order.
const JOBS: [JobKind; 5] = [
    JobKind::Sync,
    JobKind::Ingest { reprocess: false },
    JobKind::Analyze { reprocess: false },
    JobKind::Train,
    JobKind::Classify { reclassify_all: false },
];

/// Buttons to start each job and a full check, the running job's progress,
/// and whether the model has caught up with the ratings.
pub struct JobBar {
    state: Entity<LibraryState>,
    warnings_open: bool,
    _state_changes: Subscription,
}

impl JobBar {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self { state, warnings_open: false, _state_changes: state_changes }
    }

    fn render_job_button(&self, kind: JobKind, running: bool, cx: &mut Context<Self>) -> Button {
        let name = job_name(kind);
        Button::new(SharedString::from(name)).label(name).disabled(running).on_click(cx.listener(
            move |this, _, _, cx| this.state.update(cx, |state, _| state.start_job(kind)),
        ))
    }

    fn render_full_check_button(&self, cx: &mut Context<Self>) -> Button {
        let checking = *self.state.read(cx).learning() == Learning::Updating(Check::Full);
        Button::new("full-check")
            .label("Full check")
            .disabled(checking)
            .on_click(cx.listener(|this, _, _, cx| this.state.read(cx).request_full_check()))
    }

    fn render_learning(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.state.read(cx).learning();
        let color = match state {
            Learning::Failed(_) => cx.theme().danger,
            _ => cx.theme().muted_foreground,
        };
        let status = state.describe()?;
        Some(div().px_2().pb_2().text_color(color).child(status).into_any_element())
    }

    fn render_progress(&self, job: &RunningJob, cx: &mut Context<Self>) -> AnyElement {
        let status = match job.fraction() {
            Some(fraction) => format!("{}: {:.0}%", job_name(job.kind), fraction * 100.0),
            None => format!("{}: working…", job_name(job.kind)),
        };
        let warnings = job.warnings.len();

        h_flex()
            .gap_2()
            .flex_1()
            .child(div().w(px(220.)).child(Progress::new("job-progress").value(job.fraction().unwrap_or(0.0) * 100.0)))
            .child(div().child(status))
            .children(job.note.clone().map(|note| div().text_color(cx.theme().muted_foreground).truncate().child(note)))
            .children((warnings > 0).then(|| {
                Button::new("warnings")
                    .label(format!("{warnings} warnings"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.warnings_open = !this.warnings_open;
                        cx.notify();
                    }))
            }))
            .child(
                Button::new("cancel")
                    .danger()
                    .label("Cancel")
                    .on_click(cx.listener(|this, _, _, cx| this.state.read(cx).cancel_job())),
            )
            .into_any_element()
    }

    fn render_warnings(&self, job: &RunningJob, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .id("job-warnings")
            .max_h(px(160.))
            .overflow_y_scroll()
            .px_2()
            .text_color(cx.theme().muted_foreground)
            .children(job.warnings.iter().map(|warning| div().child(warning.clone())))
            .into_any_element()
    }
}

impl Render for JobBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let job = self.state.read(cx).running_job().cloned();
        let running = job.is_some();
        let buttons: Vec<_> = JOBS.iter().map(|&kind| self.render_job_button(kind, running, cx)).collect();
        let full_check = self.render_full_check_button(cx);
        let learning = self.render_learning(cx);
        let progress = job.as_ref().map(|job| self.render_progress(job, cx));
        let warnings = job
            .as_ref()
            .filter(|_| self.warnings_open)
            .map(|job| self.render_warnings(job, cx));

        v_flex()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(h_flex().gap_2().p_2().children(buttons).child(full_check).children(progress))
            .children(learning)
            .children(warnings)
    }
}
