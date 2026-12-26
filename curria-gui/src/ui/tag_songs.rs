//! The songs of the personal tag or sound tag open in the sidebar, in the
//! same table as Library.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px, rgb,
};

use crate::look::{self, PAGE_MARGIN, TEXT_MUTED};
use crate::state::{Area, LibraryState, SongOrder, counted, songs};
use crate::ui::song_list::{HEADER_HEIGHT, ROW_HEIGHT, SongList};
use crate::ui::tag_actions::TagActions;
use crate::ui::words::headline;

pub struct TagSongs {
    state: Entity<LibraryState>,
    table: Entity<TableState<SongList>>,
    actions: Entity<TagActions>,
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
            actions: cx.new(|cx| TagActions::new(state.clone(), window, cx)),
            state,
            table,
            _state_changes: state_changes,
        }
    }

    fn show_latest_songs(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let songs = state.songs_in_open_area();
        let answering = match state.navigation().current() {
            Area::PersonalTag(tag) => Some(tag.clone()),
            _ => None,
        };
        self.table.update(cx, |table, cx| {
            table.delegate_mut().answer(answering);
            // The same songs may stand at new answers, so they are taken
            // either way; only a different list is laid out again.
            let same = table.delegate().shows_the_same(&songs);
            table.delegate_mut().show(songs);
            if same {
                cx.notify();
            } else {
                table.refresh(cx);
            }
        });
        cx.notify();
    }

    /// The songs in the order the table shows them.
    pub fn order(&self, cx: &App) -> SongOrder {
        self.table.read(cx).delegate().song_order()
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
        let about = about_the_tag(state);
        v_flex()
            .size_full()
            .px(px(PAGE_MARGIN))
            .pt(px(20.))
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_between()
                    .items_end()
                    .gap(px(12.))
                    .child(headline(name, look::size::BRAND * 1.5))
                    .child(self.actions.clone()),
            )
            .child(div().text_color(rgb(TEXT_MUTED)).child(about))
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

/// How many songs a personal tag has and how well it is known; for a sound
/// tag, how many songs it has.
fn about_the_tag(state: &LibraryState) -> String {
    let Area::PersonalTag(tag) = state.navigation().current() else {
        return songs(state.songs_in_open_area().len());
    };
    let standings = state.tag_standings();
    let Some(standing) = standings.iter().find(|standing| &standing.tag == tag) else {
        return songs(0);
    };
    let answers = standing.songs.clear + standing.songs.partly;
    format!(
        "{} · {}, {} · least sure first. {}",
        songs(standing.songs.clear),
        standing.status.words(),
        counted(answers, "answer"),
        standing.explanation
    )
}
