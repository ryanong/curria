use std::sync::Arc;

use curria::ListedTrack;
use gpui_kit::base::v_flex;
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px,
};

use crate::look::PAGE_MARGIN;
use crate::state::LibraryState;
use crate::ui::song_list::{HEADER_HEIGHT, ROW_HEIGHT, SongList};
use crate::ui::toolbar::Toolbar;

/// Search, the tag filter and the song list.
pub struct LibraryScreen {
    state: Entity<LibraryState>,
    toolbar: Entity<Toolbar>,
    table: Entity<TableState<SongList>>,
    _subscriptions: Vec<Subscription>,
}

impl LibraryScreen {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let table = cx.new(|cx| {
            TableState::new(SongList::new(state.clone()), window, cx)
                .col_movable(false)
                .col_resizable(false)
                .col_selectable(false)
        });
        let subscriptions = vec![cx.observe(&state, |this, _, cx| this.show_latest_tracks(cx))];
        Self {
            toolbar: cx.new(|cx| Toolbar::new(state.clone(), window, cx)),
            state,
            table,
            _subscriptions: subscriptions,
        }
    }

    fn show_latest_tracks(&mut self, cx: &mut Context<Self>) {
        let tracks: Arc<Vec<ListedTrack>> = self.state.read(cx).shown_tracks();
        self.table.update(cx, |table, cx| {
            if !table.delegate().is_showing(&tracks) {
                table.delegate_mut().show(tracks);
                table.refresh(cx);
            }
            // The playhead moves without the list changing.
            cx.notify();
        });
        cx.notify();
    }

    fn fit_list_to(&self, window: &Window, cx: &mut Context<Self>) {
        let width = f32::from(window.viewport_size().width) - 2.0 * PAGE_MARGIN;
        self.table.update(cx, |table, cx| {
            if table.delegate_mut().fit_to(width) {
                table.refresh(cx);
            }
        });
    }
}

impl Render for LibraryScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fit_list_to(window, cx);
        v_flex()
            .size_full()
            .px(px(PAGE_MARGIN))
            .pt(px(20.))
            .child(self.toolbar.clone())
            .child(
                div().flex_1().min_h_0().mt(px(14.)).child(
                    DataTable::new(&self.table)
                        .with_size(Size::Size(px(ROW_HEIGHT)))
                        .header_row_height(px(HEADER_HEIGHT))
                        .bordered(false)
                        .scrollbar_visible(true, false),
                ),
            )
    }
}
