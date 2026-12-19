//! The songs of the personal tag or sound tag open in the sidebar, in the
//! same table as Library.

use gpui_kit::base::v_flex;
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px, rgb,
};

use crate::look::{self, PAGE_MARGIN, TEXT_MUTED};
use crate::state::{LibraryState, songs};
use crate::ui::song_list::{HEADER_HEIGHT, ROW_HEIGHT, SongList};
use crate::ui::words::headline;

pub struct TagSongs {
    state: Entity<LibraryState>,
    table: Entity<TableState<SongList>>,
    _state_changes: Subscription,
}

impl TagSongs {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let table = cx.new(|cx| {
            TableState::new(SongList::new(state.clone()), window, cx)
                .col_movable(false)
                .col_resizable(false)
                .col_selectable(false)
        });
        let state_changes = cx.observe(&state, |this, _, cx| this.show_latest_songs(cx));
        Self {
            state,
            table,
            _state_changes: state_changes,
        }
    }

    fn show_latest_songs(&mut self, cx: &mut Context<Self>) {
        let songs = self.state.read(cx).songs_in_open_area();
        self.table.update(cx, |table, cx| {
            if table.delegate().shows_the_same(&songs) {
                cx.notify();
                return;
            }
            table.delegate_mut().show(songs);
            table.refresh(cx);
        });
        cx.notify();
    }

    /// The table fits the main column, which is two thirds of what the
    /// sidebar leaves.
    pub fn fit_to(&self, width: f32, cx: &mut Context<Self>) {
        self.table.update(cx, |table, cx| {
            if table.delegate_mut().fit_to(width) {
                table.refresh(cx);
            }
        });
    }
}

impl Render for TagSongs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let name = state.navigation().current().name();
        let count = state.songs_in_open_area().len();
        v_flex()
            .size_full()
            .px(px(PAGE_MARGIN))
            .pt(px(20.))
            .child(headline(name, look::size::BRAND * 1.5))
            .child(div().text_color(rgb(TEXT_MUTED)).child(songs(count)))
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
