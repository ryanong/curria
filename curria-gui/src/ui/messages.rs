//! The messages the app shows for a moment, some with an Undo.

use std::time::Duration;

use curria::AddedSong;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::{App, Entity, Window};

use crate::state::{LibraryState, Notice};
use crate::ui::controls::outlined_button;

/// How long a message with an Undo stays; one without goes sooner.
const UNDO_STAYS: Duration = Duration::from_secs(12);

pub fn show(notice: Notice, state: &Entity<LibraryState>, window: &mut Window, cx: &mut App) {
    match notice {
        Notice::Info(message) => window.push_notification(Notification::info(message), cx),
        Notice::Error(message) => window.push_notification(Notification::error(message), cx),
        Notice::Added { message, added } => {
            window.push_notification(with_undo(message, added, state.clone()), cx);
            close_latest_in(UNDO_STAYS, window, cx);
        }
    }
}

fn with_undo(message: String, added: AddedSong, state: Entity<LibraryState>) -> Notification {
    Notification::info(message).action(move |_, _, cx| {
        let (state, added) = (state.clone(), added.clone());
        outlined_button("undo-add", "Undo", cx).on_click(cx.listener(
            move |message, _, window, cx| {
                state.update(cx, |state, cx| {
                    state.undo_add(added.clone());
                    cx.notify();
                });
                message.dismiss(window, cx);
            },
        ))
    })
}

fn close_latest_in(delay: Duration, window: &mut Window, cx: &mut App) {
    let Some(message) = window.notifications(cx).last().cloned() else {
        return;
    };
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(delay).await;
            // It may have been closed by hand by now.
            let _ = message.update_in(cx, |message, window, cx| message.dismiss(window, cx));
        })
        .detach();
}
