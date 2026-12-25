use curria::ChangeId;
use gpui_kit::base::{Disableable as _, h_flex, v_flex};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render, SharedString,
    Styled, Subscription, Window, div, px, rgb,
};

use crate::look::{self, ACCENT, BACKGROUND, SELECTED, TEXT, TEXT_MUTED};
use crate::state::{ChangeRow, LibraryState, counted};
use crate::ui::controls::{filled_button, plain_button};
use crate::ui::words::section;

/// Changes to the user's music library, kept until they say yes or no.
pub struct WaitingChangesPanel {
    state: Entity<LibraryState>,
    _subscriptions: Vec<Subscription>,
}

impl WaitingChangesPanel {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![cx.observe(&state, |_, _, cx| cx.notify())];
        Self {
            state,
            _subscriptions: subscriptions,
        }
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    fn render_row(&self, row: ChangeRow, cx: &mut Context<Self>) -> AnyElement {
        let ChangeId(number) = row.changes[0];
        let retry =
            row.partly_written.then(|| {
                let id = row.changes[0];
                let ticked = self
                    .state
                    .read(cx)
                    .sources()
                    .approvals()
                    .ticked()
                    .contains(&id);
                Checkbox::new(SharedString::from(format!("retry-{number}")))
                    .label("Write it again")
                    .checked(ticked)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.change(cx, |state| state.flip_change(id))
                    }))
            });
        let problem = row.problem.clone().map(|reason| {
            let words = if row.partly_written {
                format!("{reason}. Look at it in your music library before writing again.")
            } else {
                reason
            };
            small(words, ACCENT)
        });
        let skipped = row.changes.clone();
        v_flex()
            .py(px(12.))
            .gap(px(4.))
            .child(
                h_flex()
                    .gap(px(14.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(row.words.clone()),
                            )
                            .children(row.detail.clone().map(|detail| small(detail, TEXT_MUTED))),
                    )
                    .child(
                        plain_button(
                            SharedString::from(format!("skip-{number}")),
                            "Skip",
                            TEXT_MUTED,
                            cx,
                        )
                        .accessibility_label(format!("Skip: {}", row.words))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let skipped = skipped.clone();
                            this.change(cx, |state| state.skip_changes(skipped))
                        })),
                    ),
            )
            .children(problem)
            .children(retry)
            .into_any_element()
    }

    fn render_write(&self, home: &str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let can_write = state.can_approve();
        let hint = if state.running_job().is_some() {
            Some("You can write these once the update has finished.".to_string())
        } else {
            let reason = state.sources().approvals().blocked_by();
            reason.map(|reason| format!("{reason} to write these."))
        };
        let label = format!(
            "Write {} to {home}",
            counted(state.sources().approvals().ticked_rows(), "change")
        );
        let (fill, ink) = if can_write {
            (TEXT, BACKGROUND)
        } else {
            (SELECTED, TEXT_MUTED)
        };
        v_flex()
            .mt(px(12.))
            .gap(px(8.))
            .items_start()
            .children(hint.map(|hint| div().text_color(rgb(ACCENT)).child(hint)))
            .child(
                filled_button("write-changes", label, fill, ink, cx)
                    .h(px(48.))
                    .px(px(20.))
                    .disabled(!can_write)
                    .on_click(
                        cx.listener(|this, _, _, cx| {
                            this.change(cx, LibraryState::approve_changes)
                        }),
                    ),
            )
    }
}

impl Render for WaitingChangesPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sources = self.state.read(cx).sources();
        let home = sources.home_name().unwrap_or("Your music library");
        let rows = sources.approvals().rows();
        let empty = rows.is_empty();
        let rows: Vec<_> = rows
            .into_iter()
            .map(|row| self.render_row(row, cx))
            .collect();
        let nothing = empty.then(|| {
            div()
                .text_color(rgb(TEXT_MUTED))
                .child("Nothing is waiting.")
        });
        let write = (!empty).then(|| self.render_write(home, cx));
        v_flex()
            .child(section(
                "Waiting for your OK",
                format!(
                    "Curria won’t change {home} until you say so. It backs up the library first."
                ),
            ))
            .child(v_flex().mt(px(12.)).children(nothing).children(rows))
            .children(write)
    }
}

fn small(words: String, ink: u32) -> impl IntoElement {
    div()
        .text_size(px(look::size::SMALL))
        .text_color(rgb(ink))
        .child(words)
}
