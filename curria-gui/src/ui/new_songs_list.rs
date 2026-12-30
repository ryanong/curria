use std::ops::Range;
use std::rc::Rc;

use curria::catalog::TrackId;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollStrategy, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, UniformListScrollHandle, Window, div, prelude::FluentBuilder as _,
    px, rgb, uniform_list,
};

use crate::look::{
    self, ACCENT, BACKGROUND, BORDER, CONFIRMED, OUTLINE, PAGE_MARGIN, RAISED, SELECTED, SURFACE,
    TEXT, TEXT_MUTED,
};
use crate::state::{Answer, LibraryState, ReviewedSong, Standing, TrackRow};
use crate::ui::controls::{outlined_button, plain_button};
use crate::ui::shape::{IntensityShape, Progress};
use crate::ui::stacked_key::stacked_key;
use crate::ui::words::headline;

const ROW_HEIGHT: f32 = 52.0;
const TAGS: f32 = 200.0;
const SHAPE: f32 = 72.0;
const NUMBER: f32 = 40.0;
const LENGTH: f32 = 48.0;
const STATUS: f32 = 48.0;
/// The narrowest list that shows Intensity and BPM.
const WIDE_ENOUGH: f32 = 640.0;
/// How far a row's highlight reaches past its words.
const ROW_INSET: f32 = 12.0;

/// Every new song, always in the same order, with the open one marked. Below
/// them is the last confirmation with its undo, where it moves no song.
pub struct NewSongsList {
    state: Entity<LibraryState>,
    scroll: UniformListScrollHandle,
    shown_open: Option<TrackId>,
    /// Too narrow for the Intensity and BPM columns.
    narrow: bool,
    _state_changes: Subscription,
}

impl NewSongsList {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |this, _, cx| {
            this.keep_open_song_in_sight(cx);
            cx.notify();
        });
        Self {
            state,
            scroll: UniformListScrollHandle::new(),
            shown_open: None,
            narrow: false,
            _state_changes: state_changes,
        }
    }

    /// Leave out Intensity and BPM when the list is under `width`.
    pub fn fit_to(&mut self, width: f32, cx: &mut Context<Self>) {
        let narrow = width < WIDE_ENOUGH;
        if narrow != self.narrow {
            self.narrow = narrow;
            cx.notify();
        }
    }

    /// Scrolls only when another song opens, so the user can look around.
    fn keep_open_song_in_sight(&mut self, cx: &App) {
        let queue = self.state.read(cx).new_songs();
        let open = queue.open().map(ReviewedSong::id);
        if open == self.shown_open {
            return;
        }
        self.shown_open = open;
        if let Some(place) = queue.open_place() {
            self.scroll.scroll_to_item(place, ScrollStrategy::Nearest);
        }
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    fn render_songs(&mut self, places: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let state = self.state.read(cx);
        let (queue, tags) = (state.new_songs(), state.review_tags());
        let open = queue.open().map(ReviewedSong::id);
        let songs = queue.songs().get(places).unwrap_or_default().to_vec();
        songs
            .iter()
            .map(|song| self.render_song(song, open == Some(song.id()), &tags, cx))
            .collect()
    }

    fn render_song(
        &self,
        song: &ReviewedSong,
        is_open: bool,
        tags: &[String],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = song.id();
        let row = TrackRow::of(song.listed());
        let status = Status::of(song, is_open);
        let colours = self.state.read(cx).tag_colours();
        let chips: Vec<_> = tags
            .iter()
            .filter(|tag| song.answer_for(tag) != Answer::No)
            .take(if self.narrow { 1 } else { 2 })
            .map(|tag| tag_chip(tag, colours.of(tag)))
            .collect();
        let bpm = row.tempo.short();
        let key = self.state.read(cx).key_lines(row.key.as_ref());
        h_flex()
            .id(("new-song", id.0 as usize))
            .w_full()
            .h(px(ROW_HEIGHT))
            .gap(px(12.))
            .px(px(8.))
            .rounded(px(8.))
            .when(is_open, |line| line.bg(rgb(SELECTED)))
            .when(status == Status::Confirmed, |line| line.opacity(0.6))
            .hover(|line| line.bg(rgb(SURFACE)))
            .cursor_pointer()
            .on_click(
                cx.listener(move |this, _, _, cx| this.change(cx, |state| state.review_song(id))),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(row.title.clone()),
                    )
                    .child(small(row.artist.clone())),
            )
            .child(
                h_flex()
                    .w(px(tags_width(self.narrow)))
                    .flex_none()
                    .gap(px(6.))
                    .overflow_hidden()
                    .children(chips),
            )
            .when(!self.narrow, |line| {
                line.child(self.shape(&row)).child(cell(NUMBER, bpm))
            })
            .child(stacked_key(key, TEXT).w(px(NUMBER)).text_right())
            .when(!self.narrow, |line| line.child(cell(LENGTH, row.length())))
            .child(status.mark())
            .into_any_element()
    }

    fn shape(&self, row: &TrackRow) -> AnyElement {
        let shape = IntensityShape {
            intensity: row.intensity,
            played: None,
            progress: Progress::Playhead,
            height: 18.0,
            on_pick: Rc::new(|_, _, _| {}),
        };
        div()
            .w(px(SHAPE))
            .h(px(ROW_HEIGHT))
            .flex_none()
            .child(
                shape
                    .render_unlabelled(SharedString::from(format!("new-shape-{}", row.id.0)), None),
            )
            .into_any_element()
    }

    fn render_last_confirmed(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (song, confirmation) = self.state.read(cx).new_songs().last_confirmed()?;
        let title = song.listed().track.display_title().to_string();
        let saved = confirmation.summary();
        let undo = plain_button("undo-confirmation", "Undo", ACCENT, cx).on_click(
            cx.listener(|this, _, _, cx| this.change(cx, LibraryState::undo_confirmation)),
        );
        Some(
            h_flex()
                .flex_none()
                .gap(px(12.))
                .mx(px(ROW_INSET))
                .mt(px(12.))
                .py(px(8.))
                .pl(px(14.))
                .pr(px(8.))
                .rounded(px(12.))
                .bg(rgb(RAISED))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(title))
                        .child(small(saved)),
                )
                .child(undo)
                .into_any_element(),
        )
    }
}

impl NewSongsList {
    /// `9 to confirm`, how far along, where they came from, and Confirm all.
    fn render_count(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let queue = state.new_songs();
        let waiting = queue.waiting();
        let title = match waiting {
            0 => "No new songs left".to_string(),
            count => format!("{count} to confirm"),
        };
        let from = state
            .sources()
            .home_name()
            .map(|home| format!(" · added from {home}"))
            .unwrap_or_default();
        let read = state
            .sources()
            .standing()
            .and_then(|standing| standing.home_read_on.clone())
            .map(|day| format!(", read {day}"))
            .unwrap_or_default();
        let detail = format!("{}{from}{read}", queue.progress());
        let confirm_all = (waiting > 0).then(|| {
            outlined_button("confirm-all-guesses", "Confirm all guesses", cx).on_click(cx.listener(
                |this, _, _, cx| {
                    this.state.update(cx, |state, cx| {
                        state.confirm_all_guesses();
                        cx.notify();
                    })
                },
            ))
        });
        h_flex()
            .flex_none()
            .flex_wrap()
            .items_start()
            .gap(px(16.))
            .mb(px(20.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(200.))
                    .child(
                        div()
                            .text_size(px(look::size::CAPTION))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_MUTED))
                            .child("NEW SONGS"),
                    )
                    .child(headline(title, 32.0))
                    .child(div().text_color(rgb(TEXT_MUTED)).child(detail)),
            )
            .children(confirm_all)
    }
}

impl Render for NewSongsList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.state.read(cx).new_songs().songs().len();
        let songs = uniform_list(
            "new-songs",
            count,
            cx.processor(|this, places, _, cx| this.render_songs(places, cx)),
        )
        .track_scroll(&self.scroll)
        .flex_1()
        .min_h_0();
        v_flex()
            .size_full()
            .pt(px(24.))
            .pb(px(20.))
            .px(px(PAGE_MARGIN))
            .child(self.render_count(cx))
            .children((count > 0).then(|| header(self.narrow)))
            .child(songs)
            .children(self.render_last_confirmed(cx))
    }
}

/// Title, Tags, Intensity, BPM, Key, Length and Status over their columns.
fn header(narrow: bool) -> impl IntoElement {
    h_flex()
        .flex_none()
        .min_h(px(28.))
        .px(px(8.))
        .gap(px(12.))
        .border_b_1()
        .border_color(rgb(BORDER))
        .text_size(px(look::size::CAPTION))
        .text_color(rgb(TEXT_MUTED))
        .child(div().flex_1().min_w_0().child("Title"))
        .child(div().w(px(tags_width(narrow))).flex_none().child("Tags"))
        .when(!narrow, |header| {
            header
                .child(div().w(px(SHAPE)).flex_none().child("Intensity"))
                .child(cell(NUMBER, "BPM".into()))
        })
        .child(cell(NUMBER, "Key".into()))
        .when(!narrow, |header| {
            header.child(cell(LENGTH, "Length".into()))
        })
        .child(cell(STATUS, "Status".into()))
}

fn tags_width(narrow: bool) -> f32 {
    if narrow { TAGS / 2.0 } else { TAGS }
}

fn cell(width: f32, words: String) -> impl IntoElement {
    div()
        .w(px(width))
        .flex_none()
        .text_right()
        .whitespace_nowrap()
        .child(words)
}

fn tag_chip(tag: &str, colour: look::Rgb) -> impl IntoElement {
    h_flex()
        .flex_none()
        .gap(px(5.))
        .px(px(8.))
        .py(px(2.))
        .rounded_full()
        .bg(rgb(RAISED))
        .text_size(px(look::size::CAPTION))
        .font_weight(FontWeight::SEMIBOLD)
        .child(div().size(px(6.)).rounded_full().bg(rgb(colour)))
        .child(tag.to_string())
}

/// Where a song stands, as the ring at the end of its row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Confirmed,
    Confirming,
    Later,
    ToConfirm,
}

impl Status {
    fn of(song: &ReviewedSong, is_open: bool) -> Self {
        match song.standing() {
            _ if is_open => Self::Confirming,
            Standing::Confirmed | Standing::RatedElsewhere if !song.changed() => Self::Confirmed,
            Standing::Skipped => Self::Later,
            _ => Self::ToConfirm,
        }
    }

    fn mark(self) -> impl IntoElement {
        let ring = div()
            .size(px(18.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .text_size(px(11.))
            .font_weight(FontWeight::BOLD);
        let ring = match self {
            Self::Confirmed => ring
                .bg(rgb(CONFIRMED))
                .text_color(rgb(BACKGROUND))
                .child("✓"),
            Self::Confirming => ring.border_2().border_color(rgb(ACCENT)),
            Self::Later => ring
                .border_2()
                .border_dashed()
                .border_color(rgb(TEXT_MUTED)),
            Self::ToConfirm => ring.border_2().border_color(rgb(OUTLINE)),
        };
        h_flex().w(px(STATUS)).flex_none().justify_end().child(ring)
    }
}

fn small(words: String) -> impl IntoElement {
    div()
        .truncate()
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .child(words)
}
