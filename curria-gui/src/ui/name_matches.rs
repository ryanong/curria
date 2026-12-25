//! A search's name matches: songs and sets whose names match, above the
//! sound results, or alone when Name is chosen.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{self, ACCENT, SELECTED, SURFACE, TEXT, TEXT_MUTED};
use crate::state::{
    Area, LibraryState, NameRow, NamedSong, Scope, TrackRow, fit_words, set_size_words,
};
use crate::ui::tag_chip::tag_pill;

/// With All chosen, this many names show before "+N more".
pub const FIRST_NAMES: usize = 5;
const ROW_HEIGHT: f32 = 52.0;
const KIND: f32 = 40.0;

pub struct NameMatches {
    state: Entity<LibraryState>,
}

impl NameMatches {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state }
    }

    fn render_row(&self, index: usize, row: &NameRow, cx: &App) -> AnyElement {
        let state = self.state.clone();
        let (kind, content, selected): (&str, AnyElement, bool) = match row {
            NameRow::Set(entry) => (
                "SET",
                words(entry.name.clone(), set_size_words(entry), false),
                false,
            ),
            NameRow::Song(song) => {
                let selected = self.state.read(cx).navigation().selected() == Some(song.listed.track.id());
                ("SONG", self.song(song, selected, cx), selected)
            }
        };
        let open = row.clone();
        h_flex()
            .id(("name-row", index))
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(8.))
            .gap(px(12.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|row| row.bg(rgb(SURFACE)))
            .when(selected, |row| row.bg(rgb(SELECTED)))
            .child(
                div()
                    .flex_none()
                    .w(px(KIND))
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(TEXT_MUTED))
                    .child(kind),
            )
            .child(content)
            .on_click(move |_, _, cx: &mut App| {
                state.update(cx, |state, cx| {
                    match &open {
                        NameRow::Set(entry) => state.open_area(Area::Set(entry.id)),
                        NameRow::Song(song) => state.select_song(song.listed.track.id()),
                    }
                    cx.notify();
                })
            })
            .into_any_element()
    }

    fn song(&self, song: &NamedSong, selected: bool, cx: &App) -> AnyElement {
        let row = TrackRow::of(&song.listed);
        let colours = self.state.read(cx).tag_colours();
        let fit = fit_words(song);
        // Beside a set, how it fits goes under the title, where there is room.
        if !fit.is_empty() {
            let under = fit.into_iter().chain([row.artist.clone()]).collect::<Vec<_>>();
            return words(row.title.clone(), under.join(" · "), selected);
        }
        let tag = row
            .top_tags()
            .first()
            .map(|tag| tag_pill(tag, colours.of(&tag.name)).into_any_element());
        h_flex()
            .flex_1()
            .min_w_0()
            .gap(px(12.))
            .child(words(row.title.clone(), row.artist.clone(), selected))
            .children(tag)
            .child(
                div()
                    .flex_none()
                    .w(px(44.))
                    .text_size(px(look::size::SMALL))
                    .text_color(rgb(TEXT_MUTED))
                    .child(row.length()),
            )
            .into_any_element()
    }

    fn more_button(&self, more: usize) -> AnyElement {
        let state = self.state.clone();
        div()
            .id("more-names")
            .ml(px(KIND + 20.))
            .py(px(8.))
            .cursor_pointer()
            .text_size(px(look::size::SMALL))
            .text_color(rgb(0x7fe0c4))
            .child(format!("+{more} more"))
            .on_click(move |_, _, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.choose_scope(Scope::Name);
                    cx.notify();
                })
            })
            .into_any_element()
    }
}

impl Render for NameMatches {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let rows = state.name_rows().to_vec();
        let every = state.search().scope() == Scope::Name;
        let shown = if every { rows.len() } else { rows.len().min(FIRST_NAMES) };
        let more = rows.len() - shown;
        
        v_flex()
            .id("name-matches")
            .w_full()
            .when(every, |list| list.flex_1().min_h_0().overflow_y_scroll())
            .child(section_heading("NAMES".into()))
            .children(
                rows.iter()
                    .take(shown)
                    .enumerate()
                    .map(|(index, row)| self.render_row(index, row, cx)),
            )
            .when(more > 0, |list| list.child(self.more_button(more)))
    }
}

/// `NAMES`, `SOUNDS LIKE SUNDAY DRUMS · 48`.
pub fn section_heading(words: String) -> impl IntoElement {
    div()
        .px(px(8.))
        .pt(px(14.))
        .pb(px(6.))
        .text_size(px(look::size::CAPTION))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(TEXT_MUTED))
        .child(words)
}

fn words(title: String, under: String, selected: bool) -> AnyElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if selected { ACCENT } else { TEXT }))
                .child(title),
        )
        .child(
            div()
                .truncate()
                .text_size(px(look::size::SMALL))
                .text_color(rgb(TEXT_MUTED))
                .child(under),
        )
        .into_any_element()
}
