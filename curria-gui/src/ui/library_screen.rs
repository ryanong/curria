use std::sync::Arc;

use curria::ListedTrack;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::look::{PAGE_MARGIN, SELECTED, TEXT};
use crate::ui::compare_bar::CompareBar;
use crate::ui::controls::filled_button;
use crate::ui::narrow_song_list::NarrowSongList;

/// How wide the library is beside an expanded journey.
const NARROW_LIBRARY: f32 = 420.0;
use crate::state::LibraryState;
use crate::ui::journey_panel::{JOURNEY_WIDTH, JourneyPanel};
use crate::ui::song_list::{HEADER_HEIGHT, ROW_HEIGHT, SongList};
use crate::ui::toolbar::Toolbar;

/// Search, the tag filter and the song list.
pub struct LibraryScreen {
    state: Entity<LibraryState>,
    toolbar: Entity<Toolbar>,
    journey: Entity<JourneyPanel>,
    narrow_list: Entity<NarrowSongList>,
    compare_bar: Entity<CompareBar>,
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
            journey: cx.new(|cx| JourneyPanel::new(state.clone(), window, cx)),
            narrow_list: cx.new(|cx| NarrowSongList::new(state.clone(), cx)),
            compare_bar: cx.new(|cx| CompareBar::new(state.clone(), cx)),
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

    fn fit_list_to(&self, window: &Window, journey_hidden: bool, cx: &mut Context<Self>) {
        let beside = if journey_hidden { 0.0 } else { JOURNEY_WIDTH };
        let width = f32::from(window.viewport_size().width) - 2.0 * PAGE_MARGIN - beside;
        self.table.update(cx, |table, cx| {
            if table.delegate_mut().fit_to(width) {
                table.refresh(cx);
            }
        });
    }
}

impl LibraryScreen {
    fn render_table(&self) -> AnyElement {
        DataTable::new(&self.table)
            .with_size(Size::Size(px(ROW_HEIGHT)))
            .header_row_height(px(HEADER_HEIGHT))
            .bordered(false)
            .scrollbar_visible(true, false)
            .into_any_element()
    }

    fn render_show_journey(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .absolute()
            .right(px(PAGE_MARGIN))
            .bottom(px(16.))
            .child(
                filled_button("show-journey", "Show journey", SELECTED, TEXT, cx).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.state.update(cx, |state, cx| {
                            state.show_or_hide_journey();
                            cx.notify();
                        })
                    }),
                ),
            )
            .into_any_element()
    }
}

impl Render for LibraryScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = self.state.read(cx).journey_panel();
        let (expanded, hidden) = (panel.is_expanded(), panel.is_hidden());
        self.fit_list_to(window, hidden, cx);
        let songs = if expanded {
            self.narrow_list.clone().into_any_element()
        } else {
            self.render_table()
        };
        let library = v_flex()
            .h_full()
            .px(px(if expanded { 24. } else { PAGE_MARGIN }))
            .pt(px(20.))
            .child(self.toolbar.clone())
            .child(self.compare_bar.clone())
            .child(div().flex_1().min_h_0().mt(px(14.)).child(songs));
        h_flex()
            .relative()
            .size_full()
            .items_start()
            .child(if expanded {
                library.w(px(NARROW_LIBRARY)).flex_none()
            } else {
                library.flex_1().min_w_0()
            })
            .when(!hidden, |screen| screen.child(self.journey.clone()))
            .when(hidden, |screen| screen.child(self.render_show_journey(cx)))
    }
}
