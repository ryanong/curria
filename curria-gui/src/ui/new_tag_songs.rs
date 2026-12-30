//! The closest songs to a tag's description, each with its three answers.

use std::rc::Rc;

use curria::catalog::TrackId;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Entity, FocusHandle, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{
    self, ACCENT, BACKGROUND, ON_ACCENT, ON_PARTLY, PARTLY, RAISED, Rgb, SELECTED, TEXT,
    TEXT_MUTED, TEXT_SOFT,
};
use crate::state::{Answer, LibraryState, TagDraft, TrackRow};
use crate::ui::controls::{PlayButton, filled_button, plain_button};
use crate::ui::shape::{IntensityShape, Pick, Progress};

const ANSWERS: [(&str, Answer, Rgb, Rgb); 3] = [
    ("Yes", Answer::Yes, ACCENT, ON_ACCENT),
    ("Partly", Answer::Partly, PARTLY, ON_PARTLY),
    ("No", Answer::No, TEXT, BACKGROUND),
];

pub fn closest_songs(
    state: &Entity<LibraryState>,
    draft: &TagDraft,
    focus: &FocusHandle,
    cx: &App,
) -> AnyElement {
    let library = state.read(cx);
    let rows: Vec<_> = draft
        .shown_songs()
        .iter()
        .filter_map(|id| library.tracks().find_unhidden(*id))
        .map(|listed| song_row(state, &TrackRow::of(listed), draft, focus, cx))
        .collect();
    let more = draft.has_more_songs().then(|| {
        let state = state.clone();
        h_flex().child(
            plain_button("more-songs", "Show 10 more", ACCENT, cx).on_click(move |_, _, cx| {
                change(&state, cx, LibraryState::show_more_closest_songs)
            }),
        )
    });
    v_flex().children(rows).children(more).into_any_element()
}

fn change(state: &Entity<LibraryState>, cx: &mut App, change: impl FnOnce(&mut LibraryState)) {
    state.update(cx, |state, cx| {
        change(state);
        cx.notify();
    });
}

fn song_row(
    state: &Entity<LibraryState>,
    row: &TrackRow,
    draft: &TagDraft,
    focus: &FocusHandle,
    cx: &App,
) -> AnyElement {
    let (id, select, focus) = (row.id, state.clone(), focus.clone());
    let selected = draft.selected() == Some(id);
    h_flex()
        .id(element_id("closest", id))
        .flex_none()
        .px(px(8.))
        .rounded(px(10.))
        .when(selected, |row| row.bg(rgb(SELECTED)))
        .cursor_pointer()
        .on_click(move |_, window, cx| {
            window.focus(&focus, cx);
            change(&select, cx, |state| state.select_for_tag(id));
        })
        .min_h(px(52.))
        .py(px(4.))
        .gap(px(14.))
        .border_t_1()
        .border_color(rgb(RAISED))
        .child(play_button(state, row, cx))
        .child(title_and_artist(row))
        .child(
            div()
                .flex_none()
                .w(px(120.))
                .h(px(44.))
                .child(shape(state, row, cx)),
        )
        .child(
            div()
                .flex_none()
                .w(px(44.))
                .text_right()
                .text_color(rgb(TEXT_MUTED))
                .child(row.length()),
        )
        .child(
            h_flex()
                .flex_none()
                .gap(px(6.))
                .children(answer_buttons(state, row, draft, cx)),
        )
        .into_any_element()
}

fn play_button(state: &Entity<LibraryState>, row: &TrackRow, cx: &App) -> impl IntoElement + use<> {
    let player = state.read(cx).player();
    let playing = player.has_loaded(row.id) && player.is_playing();
    let (fill, ink) = if playing {
        (TEXT, BACKGROUND)
    } else {
        (RAISED, TEXT)
    };
    let (id, state) = (row.id, state.clone());
    PlayButton {
        playing,
        diameter: 44.0,
        icon: 16.0,
        fill,
        ink,
    }
    .render(element_id("play-closest", id), &row.title, cx)
    .on_click(move |_, _, cx: &mut App| {
        change(&state, cx, |state| {
            state.play_or_pause(id, state.closest_songs_order())
        })
    })
}

fn title_and_artist(row: &TrackRow) -> impl IntoElement + use<> {
    v_flex()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(row.title.clone()),
        )
        .child(
            div()
                .truncate()
                .text_size(px(look::size::SMALL))
                .text_color(rgb(TEXT_MUTED))
                .child(row.artist.clone()),
        )
}

fn shape(state: &Entity<LibraryState>, row: &TrackRow, cx: &App) -> impl IntoElement + use<> {
    let id = row.id;
    let played = state.read(cx).player().playhead(id);
    let state = state.clone();
    let on_pick: Pick = Rc::new(move |fraction, _, cx| {
        change(&state, cx, |state| {
            state.play(id, fraction, state.closest_songs_order())
        })
    });
    IntensityShape {
        intensity: row.intensity,
        played,
        progress: Progress::Playhead,
        height: 32.0,
        on_pick: Some(on_pick),
    }
    .render(element_id("shape-closest", id))
}

fn answer_buttons(
    state: &Entity<LibraryState>,
    row: &TrackRow,
    draft: &TagDraft,
    cx: &App,
) -> Vec<AnyElement> {
    let (id, given) = (row.id, draft.answer_for(row.id));
    ANSWERS
        .into_iter()
        .map(|(word, answer, fill, ink)| {
            let chosen = given == Some(answer);
            let (fill, ink) = if chosen {
                (fill, ink)
            } else {
                (RAISED, TEXT_SOFT)
            };
            let state = state.clone();
            filled_button(element_id(word, id), word, fill, ink, cx)
                .min_w(px(72.))
                .accessibility_label(format!("{word}, {}", row.title))
                .toggled(chosen)
                .on_click(move |_, _, cx| {
                    change(&state, cx, |state| state.answer_for_tag(id, answer))
                })
                .into_any_element()
        })
        .collect()
}

fn element_id(name: &str, song: TrackId) -> SharedString {
    SharedString::from(format!("{name}-{}", song.0))
}
