use std::sync::Arc;

use curria::ListedTrack;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px, relative, rgb,
};

use crate::look::{self, ASIDE, PAGE_MARGIN, TEXT_MUTED};
use crate::ui::compare_bar::CompareBar;
use crate::ui::narrow_song_list::NarrowSongList;
use crate::ui::welcome::WelcomePanel;
use crate::ui::words::headline;

/// The widest the library gets beside a set.
pub const NARROW_LIBRARY: f32 = 420.0;
use crate::state::{Area, LibraryState};
use crate::ui::set_panel::SetPanel;
use crate::ui::song_list::{HEADER_HEIGHT, ROW_HEIGHT, SongList};
use crate::ui::toolbar::Toolbar;

/// Search, the tag filter and the song list.
pub struct LibraryScreen {
    state: Entity<LibraryState>,
    toolbar: Entity<Toolbar>,
    set: Entity<SetPanel>,
    narrow_list: Entity<NarrowSongList>,
    compare_bar: Entity<CompareBar>,
    table: Entity<TableState<SongList>>,
    welcome: Entity<WelcomePanel>,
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
            set: cx.new(|cx| SetPanel::new(state.clone(), window, cx)),
            narrow_list: cx.new(|cx| NarrowSongList::new(state.clone(), cx)),
            compare_bar: cx.new(|cx| CompareBar::new(state.clone(), cx)),
            welcome: cx.new(|cx| WelcomePanel::new(state.clone(), cx)),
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

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.toolbar
            .update(cx, |toolbar, cx| toolbar.focus_search(window, cx));
    }

    /// Lay the table's columns out for this width.
    pub fn fit_to(&self, width: f32, cx: &mut Context<Self>) {
        self.set.update(cx, |set, cx| set.fit_to(width, cx));
        let narrow = width < crate::ui::set_panel::WIDE_ENOUGH;
        self.narrow_list
            .update(cx, |list, cx| list.fit_to(narrow, cx));
        self.table.update(cx, |table, cx| {
            if table.delegate_mut().fit_to(width) {
                table.refresh(cx);
            }
        });
    }
}

impl LibraryScreen {
    /// `Library  1,011 songs · 86 hours`.
    fn render_heading(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let summary = self.state.read(cx).tracks().summary();
        h_flex()
            .mt(px(16.))
            .items_baseline()
            .gap(px(12.))
            .child(headline("Library".into(), look::size::SECTION + 8.))
            .child(
                div()
                    .text_size(px(look::size::SMALL))
                    .text_color(rgb(TEXT_MUTED))
                    .child(summary),
            )
    }

    fn render_table(&self) -> AnyElement {
        DataTable::new(&self.table)
            .with_size(Size::Size(px(ROW_HEIGHT)))
            .header_row_height(px(HEADER_HEIGHT))
            .bordered(false)
            .scrollbar_visible(true, false)
            .into_any_element()
    }
}

impl Render for LibraryScreen {
    /// Library is the full table. A set fills the screen, with the library
    /// narrowed beside it to suggest what comes next.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let in_set = matches!(self.state.read(cx).navigation().current(), Area::Set(_));
        if in_set {
            return self.render_set_screen().into_any_element();
        }
        let first_launch = self.state.read(cx).sources().is_first_launch();
        let songs = if first_launch {
            self.welcome.clone().into_any_element()
        } else {
            self.render_table()
        };
        v_flex()
            .size_full()
            .px(px(PAGE_MARGIN))
            .pt(px(20.))
            .when(!first_launch, |library| {
                library
                    .child(self.toolbar.clone())
                    .child(self.render_heading(cx))
                    .child(self.compare_bar.clone())
            })
            .child(div().flex_1().min_h_0().mt(px(14.)).child(songs))
            .into_any_element()
    }
}

impl LibraryScreen {
    /// The set, and beside it what could come next.
    fn render_set_screen(&self) -> impl IntoElement + use<> {
        let suggestions = v_flex()
            .flex_shrink(1.)
            .w(relative(0.4))
            .min_w(px(300.))
            .max_w(px(NARROW_LIBRARY))
            .h_full()
            .px(px(24.))
            .pt(px(24.))
            .bg(rgb(ASIDE))
            .child(self.compare_bar.clone())
            .child(div().mt(px(14.)).child(self.toolbar.clone()))
            .child(div().flex_1().min_h_0().mt(px(14.)).child(self.narrow_list.clone()));
        h_flex()
            .size_full()
            .items_start()
            .child(self.set.clone())
            .child(suggestions)
    }
}
