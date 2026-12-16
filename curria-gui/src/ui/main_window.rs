use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::table::{DataTable, TableEvent, TableState};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px,
};

use crate::state::{LibraryState, Notice};
use crate::ui::candidate_panel::CandidatePanel;
use crate::ui::job_bar::JobBar;
use crate::ui::playlists_panel::PlaylistsPanel;
use crate::ui::toolbar::Toolbar;
use crate::ui::track_detail::TrackDetail;
use crate::ui::track_table::TrackTable;

pub struct MainWindow {
    state: Entity<LibraryState>,
    toolbar: Entity<Toolbar>,
    job_bar: Entity<JobBar>,
    playlists: Entity<PlaylistsPanel>,
    table: Entity<TableState<TrackTable>>,
    detail: Entity<TrackDetail>,
    candidates: Entity<CandidatePanel>,
    _subscriptions: Vec<Subscription>,
}

impl MainWindow {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let table = cx.new(|cx| TableState::new(TrackTable::default(), window, cx));
        let subscriptions = vec![
            cx.observe_in(&state, window, Self::on_state_change),
            cx.subscribe(&table, Self::on_table_event),
        ];
        state.update(cx, |state, _| {
            state.refresh_tracks();
            state.refresh_playlists();
        });
        Self {
            toolbar: cx.new(|cx| Toolbar::new(state.clone(), window, cx)),
            job_bar: cx.new(|cx| JobBar::new(state.clone(), cx)),
            playlists: cx.new(|cx| PlaylistsPanel::new(state.clone(), window, cx)),
            detail: cx.new(|cx| TrackDetail::new(state.clone(), window, cx)),
            candidates: cx.new(|cx| CandidatePanel::new(state.clone(), window, cx)),
            state,
            table,
            _subscriptions: subscriptions,
        }
    }

    fn on_state_change(&mut self, state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) {
        let notices = state.update(cx, |state, _| state.take_notices());
        for notice in notices {
            window.push_notification(notification(notice), cx);
        }
        self.show_latest_tracks(cx);
    }

    fn on_table_event(&mut self, table: Entity<TableState<TrackTable>>, event: &TableEvent, cx: &mut Context<Self>) {
        let TableEvent::SelectRow(row_ix) = event else { return };
        let Some(id) = table.read(cx).delegate().track_id(*row_ix) else { return };
        self.state.update(cx, |state, cx| {
            state.select(id);
            cx.notify();
        });
    }

    fn show_latest_tracks(&mut self, cx: &mut Context<Self>) {
        let tracks = self.state.read(cx).shown_tracks();
        self.table.update(cx, |table, cx| {
            if table.delegate().is_showing(&tracks) {
                return;
            }
            table.delegate_mut().show(tracks);
            table.refresh(cx);
        });
        cx.notify();
    }
}

fn notification(notice: Notice) -> Notification {
    match notice {
        Notice::Info(message) => Notification::info(message),
        Notice::Error(message) => Notification::error(message),
    }
}

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .on_mouse_move(cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()))
            .on_scroll(cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()))
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()))
            .capture_key_down(cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()))
            .child(self.toolbar.clone())
            .child(self.job_bar.clone())
            .child(
                h_flex().flex_1().overflow_hidden().child(
                    h_resizable("body")
                        .child(resizable_panel().size(px(280.)).child(self.playlists.clone()))
                        .child(resizable_panel().child(DataTable::new(&self.table).stripe(true)))
                        .child(
                            resizable_panel().size(px(380.)).child(
                                v_flex()
                                    .size_full()
                                    .child(self.detail.clone())
                                    .child(div().flex_1())
                                    .child(self.candidates.clone()),
                            ),
                        ),
                ),
            )
    }
}
