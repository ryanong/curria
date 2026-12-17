use std::ops::Range;

use curria::catalog::TrackId;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollStrategy, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, UniformListScrollHandle, Window, div, px, rgb, uniform_list,
};

use crate::look::{self, ACCENT, ASIDE, RAISED, SELECTED, TEXT, TEXT_MUTED};
use crate::state::{LibraryState, ReviewedSong, Standing};
use crate::ui::controls::{filled_button, plain_button};

const ROW_HEIGHT: f32 = 73.0;
/// How far a row's highlight reaches past its words.
const ROW_INSET: f32 = 12.0;

/// Every new song, always in the same order, with the open one marked. Below
/// them is the last confirmation with its undo, where it moves no song.
pub struct NewSongsList {
    state: Entity<LibraryState>,
    scroll: UniformListScrollHandle,
    shown_open: Option<TrackId>,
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
            _state_changes: state_changes,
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
        let title = song.listed().track.display_title().to_string();
        let has_answers = song.has_suggestions() || song.changed() || !song.is_unrated();
        let summary = if has_answers {
            song.summary(tags)
        } else {
            "No suggested tags".into()
        };
        let about = match song.standing() {
            Standing::Skipped => format!("Skipped. {summary}"),
            _ => summary.clone(),
        };
        let can_be_confirmed = if is_open {
            !song.is_settled() && !tags.is_empty()
        } else {
            song.can_be_confirmed_from_the_list()
        };
        let confirm = can_be_confirmed.then(|| {
            let fill = if is_open { ASIDE } else { SELECTED };
            let button = SharedString::from(format!("confirm-{}", id.0));
            filled_button(button, "Confirm", fill, TEXT, cx)
                .accessibility_label(format!("Confirm {title} as {summary}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    // Confirming is not also a click on the row.
                    cx.stop_propagation();
                    this.change(cx, |state| state.confirm_new_song(id))
                }))
        });
        let standing = match song.standing() {
            _ if song.changed() => None,
            Standing::Waiting | Standing::Skipped => None,
            Standing::Confirmed => Some(standing_word("Confirmed")),
            Standing::RatedElsewhere => Some(standing_word("Rated")),
        };
        h_flex()
            .id(("new-song", id.0 as usize))
            .w_full()
            .h(px(ROW_HEIGHT))
            .gap(px(12.))
            .px(px(ROW_INSET))
            .rounded(px(10.))
            .bg(rgb(if is_open { SELECTED } else { ASIDE }))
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
                            .child(title),
                    )
                    .child(small(about)),
            )
            .children(standing)
            .children(confirm)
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
            .pt(px(20.))
            .pb(px(20.))
            .px(px(12.))
            .bg(rgb(ASIDE))
            .children((count > 0).then(heading))
            .child(songs)
            .children(self.render_last_confirmed(cx))
    }
}

fn heading() -> impl IntoElement {
    v_flex()
        .flex_none()
        .gap(px(2.))
        .px(px(ROW_INSET))
        .pb(px(8.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT_MUTED))
                .child("New songs"),
        )
        .child(small("Know it already? Confirm it from here.".into()))
}

fn standing_word(word: &'static str) -> impl IntoElement {
    div()
        .flex_none()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(ACCENT))
        .child(word)
}

fn small(words: String) -> impl IntoElement {
    div()
        .truncate()
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .child(words)
}
