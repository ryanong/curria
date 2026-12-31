//! The songs of the personal tag or sound tag open in the sidebar, in the
//! same table as Library, with its songs and its suggestions on tabs.

use curria::catalog::TrackId;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, ScrollStrategy,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{self, ASIDE, PAGE_MARGIN, SELECTED, TEXT, TEXT_MUTED};
use crate::state::{Area, LibraryState, SongOrder, TagTab, with_thousands};
use crate::ui::answer_keys::render_answer_keys;
use crate::ui::controls::filled_button;
use crate::ui::song_columns::ListKind;
use crate::ui::song_list::{FeelColumn, HEADER_HEIGHT, SongList};
use crate::ui::song_row::ROW_HEIGHT;
use crate::ui::tag_actions::TagActions;
use crate::ui::tag_details::render_tag_details;
use crate::ui::words::headline;

/// A song's row in a low window: its play button and two lines, no more.
const LOW_ROW: f32 = 44.0;

pub struct TagSongs {
    state: Entity<LibraryState>,
    /// The songs that have the personal tag.
    songs: Entity<TableState<SongList>>,
    /// The songs that have the sound tag, sorted apart from a personal tag's.
    sound_songs: Entity<TableState<SongList>>,
    suggestions: Entity<TableState<SongList>>,
    /// The suggestion last scrolled to, so the user can look around.
    in_sight: Option<TrackId>,
    actions: Entity<TagActions>,
    _state_changes: Subscription,
}

fn new_table(
    state: &Entity<LibraryState>,
    kind: ListKind,
    window: &mut Window,
    cx: &mut Context<TagSongs>,
) -> Entity<TableState<SongList>> {
    cx.new(|cx| {
        TableState::new(SongList::new(state.clone(), kind), window, cx)
            .col_movable(false)
            .col_resizable(false)
            .col_selectable(false)
            // The app keeps the selected song, for the keys to move.
            .row_selectable(false)
    })
}

impl TagSongs {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |this, _, cx| {
            this.show_latest_songs(cx);
            this.keep_selected_suggestion_in_sight(cx);
        });
        Self {
            actions: cx.new(|cx| TagActions::new(state.clone(), window, cx)),
            songs: new_table(&state, ListKind::Songs, window, cx),
            sound_songs: new_table(&state, ListKind::Songs, window, cx),
            suggestions: new_table(&state, ListKind::WithButtons, window, cx),
            in_sight: None,
            state,
            _state_changes: state_changes,
        }
    }

    /// The table of the open tab.
    fn table(&self, cx: &App) -> &Entity<TableState<SongList>> {
        let state = self.state.read(cx);
        match state.navigation().current() {
            _ if state.is_answering_suggestions() => &self.suggestions,
            Area::SoundTag(_) => &self.sound_songs,
            _ => &self.songs,
        }
    }

    fn show_latest_songs(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let area = state.navigation().current();
        if !area.is_a_tag() {
            return;
        }
        let songs = state.songs_in_open_area();
        let feel = match area {
            Area::PersonalTag(tag) if state.is_answering_suggestions() => {
                FeelColumn::Answers(format!("Feels {tag}?"))
            }
            Area::PersonalTag(tag) => FeelColumn::TagsFrom(tag.clone()),
            area if state.is_answering_suggestions() => {
                FeelColumn::Answers(format!("Has {}?", area.name()))
            }
            _ => FeelColumn::Tags,
        };
        self.table(cx).clone().update(cx, |table, cx| {
            table.delegate_mut().show_feel(feel);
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

    /// The answer keys move the selection down, out of the window in the end.
    fn keep_selected_suggestion_in_sight(&mut self, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let selected = state
            .is_answering_suggestions()
            .then(|| state.navigation().selected())
            .flatten();
        if selected == self.in_sight {
            return;
        }
        self.in_sight = selected;
        let table = self.suggestions.read(cx);
        let order = table.delegate().song_order();
        if let Some(row) = order.iter().position(|&song| Some(song) == selected) {
            table
                .vertical_scroll_handle
                .scroll_to_item(row, ScrollStrategy::Nearest);
        }
    }

    /// The songs in the order the open table shows them.
    pub fn order(&self, cx: &App) -> SongOrder {
        self.table(cx).read(cx).delegate().song_order()
    }

    /// The tables fit the main column, which is two thirds of what the
    /// sidebar leaves.
    pub fn fit_to(&self, width: f32, cx: &mut Context<Self>) {
        for table in [&self.songs, &self.sound_songs, &self.suggestions] {
            table.update(cx, |table, cx| {
                if table.delegate_mut().fit_to(width) {
                    table.refresh(cx);
                }
            });
        }
    }

    fn render_tabs(&self, is_tight: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let tabs = [
            (TagTab::Songs, "Songs", state.songs_with_open_tag()),
            (
                TagTab::Suggestions,
                "Suggestions",
                state.suggestions_for_open_tag(),
            ),
        ];
        let open = state.tag_tab();
        h_flex()
            .flex_none()
            .mt(px(if is_tight { 2. } else { 14. }))
            .gap(px(4.))
            .children(tabs.map(|(tab, name, count)| {
                let is_open = tab == open;
                let (fill, ink) = if is_open {
                    (SELECTED, TEXT)
                } else {
                    (ASIDE, TEXT_MUTED)
                };
                let words = format!("{name} · {}", with_thousands(count));
                filled_button(name, words, fill, ink, cx)
                    .toggled(is_open)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.update(cx, |state, cx| {
                            state.open_tag_tab(tab);
                            cx.notify();
                        })
                    }))
            }))
    }
}

impl Render for TagSongs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let open = state.navigation().current();
        let name = open.name();
        let note = state.suggestions_note();
        let lists_suggestions = state.lists_suggestions();
        let is_sound = matches!(open, Area::SoundTag(_));
        let is_tight = has_low_rows(state, window);
        let title = if is_tight {
            let title = headline(name, look::size::BRAND);
            div().min_w_0().truncate().child(title).into_any_element()
        } else {
            headline(name, look::size::BRAND * 1.5).into_any_element()
        };
        let about = render_about(&self.state, cx);
        let table = self.table(cx).clone();
        v_flex()
            .size_full()
            .px(px(PAGE_MARGIN))
            .pt(px(if is_tight { 8. } else { 20. }))
            .child(
                h_flex()
                    .when(!is_tight, |heading| heading.flex_wrap())
                    .justify_between()
                    .map(|heading| {
                        if is_tight {
                            heading.items_center()
                        } else {
                            heading.items_end()
                        }
                    })
                    .gap(px(12.))
                    .child(title)
                    .child(self.actions.clone()),
            )
            // In a low window the note on suggestions says this alone.
            .when(is_sound && !(is_tight && lists_suggestions), |page| {
                page.child(quiet("Sound tag, most alike first"))
            })
            .children(about)
            .child(self.render_tabs(is_tight, cx))
            .when(!note.is_empty(), |page| page.child(quiet(note)))
            .when(lists_suggestions, |page| {
                page.child(render_answer_keys(&self.state, cx))
            })
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .mt(px(if is_tight { 4. } else { 14. }))
                    .when(is_tight, |list| list.line_height(px(19.)))
                    .child(
                        DataTable::new(&table)
                            .with_size(Size::Size(px(if is_tight { LOW_ROW } else { ROW_HEIGHT })))
                            .header_row_height(px(HEADER_HEIGHT))
                            .bordered(false)
                            .scrollbar_visible(true, false),
                    ),
            )
    }
}

/// A sound tag keeps six songs in sight in the lowest window.
pub fn has_low_rows(state: &LibraryState, window: &Window) -> bool {
    let is_sound = matches!(state.navigation().current(), Area::SoundTag(_));
    is_sound && f32::from(window.viewport_size().height) < look::LOW_WINDOW
}

fn quiet(words: &'static str) -> impl IntoElement {
    div()
        .mt(px(8.))
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .child(words)
}

/// How well a personal tag is known. A sound tag is not learned.
fn render_about(state: &Entity<LibraryState>, cx: &App) -> Option<impl IntoElement + use<>> {
    let library = state.read(cx);
    let Area::PersonalTag(tag) = library.navigation().current() else {
        return None;
    };
    let standings = library.tag_standings();
    let standing = standings.iter().find(|standing| &standing.tag == tag)?;
    Some(render_tag_details(standing, state, cx))
}
