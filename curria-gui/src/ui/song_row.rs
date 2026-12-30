//! The library's song row, cell by cell, for every list that draws songs the
//! same way.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext as _, Div, ElementId, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, div, px, rgb,
};

use crate::look::{
    self, ACCENT, ON_ACCENT, RAISED, SELECTED, SURFACE, TEXT, TEXT_MUTED, TEXT_SOFT,
};
use crate::state::{LibraryState, SongOrder, TrackRow};
use crate::ui::controls::PlayButton;
use crate::ui::set_drag::{DragPreview, DraggedSong};
use crate::ui::shape::{IntensityShape, Pick, Progress};
use crate::ui::song_columns::GAP;
use crate::ui::song_menu::{opens_song_menu, selected_row_marker};
use crate::ui::stacked_key::stacked_key;

pub const ROW_HEIGHT: f32 = 60.0;

/// One song as a list shows it.
pub struct SongRow<'a> {
    pub state: &'a Entity<LibraryState>,
    pub row: &'a TrackRow,
    /// The list it is played from.
    pub list: SongOrder,
}

impl SongRow<'_> {
    /// The whole row: a click selects the song, and it can be dragged.
    pub fn frame(&self, id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
        let song = self.row.id;
        let state = self.state.read(cx);
        let selected = state.navigation().selected() == Some(song);
        let loaded = state.player().has_loaded(song);
        let dragged = DraggedSong {
            id: song,
            title: self.row.title.clone().into(),
        };
        let select = self.state.clone();
        let frame = opens_song_menu(div().id(id), song, self.state)
            .cursor_pointer()
            .on_click(move |_, _, cx: &mut App| {
                select.update(cx, |state, cx| {
                    state.select_song(song);
                    cx.notify();
                })
            })
            .on_drag(dragged, |song, grabbed_at, _, cx| {
                cx.new(|_| DragPreview::beside_pointer(song.title.clone(), grabbed_at))
            });
        match (selected, loaded) {
            (true, _) => frame
                .relative()
                .bg(rgb(SELECTED))
                .child(selected_row_marker(song, self.state)),
            (false, true) => frame.bg(rgb(SURFACE)),
            (false, false) => frame,
        }
    }

    pub fn play_button(&self, cx: &App) -> AnyElement {
        let player = self.state.read(cx).player();
        let loaded = player.has_loaded(self.row.id);
        let (fill, ink) = if loaded {
            (ACCENT, ON_ACCENT)
        } else {
            (RAISED, TEXT)
        };
        let (id, state, list) = (self.row.id, self.state.clone(), self.list.clone());
        PlayButton {
            playing: loaded && player.is_playing(),
            diameter: 40.0,
            icon: 14.0,
            fill,
            ink,
        }
        .render(
            SharedString::from(format!("play-{}", id.0)),
            &self.row.title,
            cx,
        )
        .on_click(move |_, _, cx: &mut App| {
            state.update(cx, |state, cx| {
                state.play_or_pause(id, list.clone());
                cx.notify();
            })
        })
        .into_any_element()
    }

    /// The title, and under it the artist and how like the search it is.
    pub fn song(&self, likeness: Option<&str>) -> AnyElement {
        let artist = self.row.artist.clone();
        let likeness = likeness.map(|likeness| match artist.is_empty() {
            true => likeness.to_string(),
            false => format!(" · {likeness}"),
        });
        let under = div()
            .flex()
            .whitespace_nowrap()
            .child(div().min_w_0().truncate().child(artist))
            .children(
                likeness
                    .map(|likeness| div().flex_none().text_color(rgb(TEXT_SOFT)).child(likeness)),
            );
        div()
            .id(("song", self.row.id.0 as u64))
            .test_support()
            .w_full()
            .min_w_0()
            .child(two_lines(self.row.title.clone(), under))
            .into_any_element()
    }

    pub fn shape(&self, cx: &App) -> AnyElement {
        let (id, state, list) = (self.row.id, self.state.clone(), self.list.clone());
        let on_pick: Pick = Rc::new(move |fraction, _, cx| {
            state.update(cx, |state, cx| {
                state.play(id, fraction, list.clone());
                cx.notify();
            })
        });
        let shape = IntensityShape {
            intensity: self.row.intensity,
            played: self.state.read(cx).player().playhead(id),
            progress: Progress::Playhead,
            height: 28.0,
            on_pick: Some(on_pick),
        };
        div()
            .w_full()
            .h(px(44.))
            .child(shape.render(SharedString::from(format!("shape-{}", id.0))))
            .into_any_element()
    }

    pub fn tempo(&self) -> AnyElement {
        soft(self.row.tempo.short()).into_any_element()
    }

    pub fn key(&self, cx: &App) -> AnyElement {
        let lines = self.state.read(cx).key_lines(self.row.key.as_ref());
        stacked_key(lines, TEXT_SOFT)
            .text_size(px(look::size::SMALL))
            .into_any_element()
    }

    pub fn length(&self) -> AnyElement {
        soft(self.row.length()).into_any_element()
    }
}

/// The space one place of a row takes, as tall as the row.
pub fn cell() -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .pr(px(GAP))
        .text_size(px(look::size::BODY))
        .text_color(rgb(TEXT))
}

/// A name with quieter words under it.
pub fn two_lines(name: String, under: impl IntoElement) -> AnyElement {
    div()
        .w_full()
        .min_w_0()
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(name),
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

/// A number or a few words beside the song.
pub fn soft(words: String) -> Div {
    div().text_color(rgb(TEXT_SOFT)).child(words)
}
