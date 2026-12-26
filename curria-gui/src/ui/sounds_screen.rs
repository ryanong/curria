//! Find a sound in curria's vocabulary, hear its songs, and keep it as a
//! sound tag.

use curria::catalog::TrackId;
use curria::{SoundSong, TermSummary};
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, px, rgb,
};

use crate::look::{
    self, ACCENT, ASIDE, BACKGROUND, ON_ACCENT, PAGE_MARGIN, RAISED, SELECTED, TEXT, TEXT_MUTED,
    TEXT_SOFT,
};
use crate::state::{LibraryState, TermGroup, TrackRow, songs};
use crate::ui::controls::{PlayButton, filled_button, outlined_button};

const TERMS_WIDTH: f32 = 320.0;

pub struct SoundsScreen {
    state: Entity<LibraryState>,
    filter: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl SoundsScreen {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Find a sound: drums, vocal, piano…")
        });
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&filter, window, Self::on_filter),
        ];
        Self {
            state,
            filter,
            _subscriptions: subscriptions,
        }
    }

    /// Typing filters the vocabulary; the typed text is never a term itself.
    fn on_filter(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::Change = event {
            let typed = input.read(cx).value().to_string();
            change(&self.state, cx, |state| state.filter_sounds(typed));
        }
    }

    fn render_terms(&self, cx: &mut Context<Self>) -> AnyElement {
        let sounds = self.state.read(cx).sounds();
        let opened = sounds.opened().map(str::to_string);
        let groups: Vec<_> = sounds
            .groups()
            .into_iter()
            .map(|group| render_group(&self.state, group, opened.as_deref(), cx))
            .collect();
        v_flex()
            .id("sound-terms")
            .flex_none()
            .w(px(TERMS_WIDTH))
            .h_full()
            .p(px(16.))
            .gap(px(16.))
            .rounded(px(12.))
            .bg(rgb(ASIDE))
            .overflow_y_scroll()
            .child(
                Input::new(&self.filter)
                    .aria_label("Find a sound")
                    .h(px(40.)),
            )
            .children(groups)
            .child(
                div()
                    .text_size(px(look::size::SMALL))
                    .text_color(rgb(TEXT_MUTED))
                    .child("Only sounds curria has learned to recognise are listed."),
            )
            .into_any_element()
    }

    fn render_songs(&self, cx: &mut Context<Self>) -> AnyElement {
        let library = self.state.read(cx);
        let sounds = library.sounds();
        let Some(summary) = sounds.opened_summary().cloned() else {
            return placeholder("Pick a sound to hear its songs.");
        };
        let saved = summary.saved;
        let rows: Vec<_> = sounds
            .songs()
            .into_iter()
            .filter_map(|song| {
                let listed = library.tracks().find(song.track_id)?;
                Some(song_row(
                    &self.state,
                    song,
                    &TrackRow::of(listed),
                    saved,
                    cx,
                ))
            })
            .collect();
        v_flex()
            .id("sound-songs")
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(24.))
            .py(px(20.))
            .rounded(px(12.))
            .bg(rgb(ASIDE))
            .overflow_y_scroll()
            .child(self.render_heading(&summary, cx))
            .children(rows)
            .into_any_element()
    }

    fn render_heading(&self, summary: &TermSummary, cx: &mut Context<Self>) -> AnyElement {
        let (kind, explanation) = if summary.saved {
            (
                "SOUND TAG",
                "Added by how they sound, most alike first. Switch one off if it’s wrong.",
            )
        } else {
            (
                "SOUND",
                "Songs that sound like this, most alike first. Save it to tag them all.",
            )
        };
        let action = if summary.saved {
            outlined_button("remove-sound", "Remove sound tag", cx).on_click(cx.listener(
                |this, _, _, cx| change(&this.state, cx, LibraryState::remove_open_sound),
            ))
        } else {
            filled_button("save-sound", "Save as sound tag", ACCENT, ON_ACCENT, cx).on_click(
                cx.listener(|this, _, _, cx| {
                    change(&this.state, cx, LibraryState::save_open_sound)
                }),
            )
        };
        h_flex()
            .flex_none()
            .flex_wrap()
            .items_end()
            .gap(px(12.))
            .pb(px(16.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(240.))
                    .child(
                        div()
                            .text_size(px(look::size::CAPTION))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT_MUTED))
                            .child(kind),
                    )
                    .child(
                        div()
                            .font_family(look::font::DISPLAY)
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(32.))
                            .child(summary.term.text.clone()),
                    )
                    .child(
                        div()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!("{} · {explanation}", songs(summary.songs))),
                    ),
            )
            .child(action.h(px(40.)).px(px(16.)))
            .into_any_element()
    }
}

fn render_group(
    state: &Entity<LibraryState>,
    group: TermGroup,
    opened: Option<&str>,
    cx: &App,
) -> AnyElement {
    v_flex()
        .gap(px(2.))
        .child(
            div()
                .px(px(10.))
                .pb(px(4.))
                .text_size(px(look::size::CAPTION))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(TEXT_MUTED))
                .child(group.name.to_uppercase()),
        )
        .children(group.terms.iter().map(|term| {
            let is_open = opened == Some(term.term.text.as_str());
            term_row(state, &group.name, term, is_open, cx)
        }))
        .into_any_element()
}

fn term_row(
    state: &Entity<LibraryState>,
    group: &str,
    summary: &TermSummary,
    is_open: bool,
    cx: &App,
) -> AnyElement {
    let (fill, ink) = if is_open {
        (SELECTED, TEXT)
    } else {
        (ASIDE, TEXT_SOFT)
    };
    let term = summary.term.text.clone();
    let id = SharedString::from(format!("sound-{group}-{term}"));
    let saved = summary.saved.then(|| {
        div()
            .text_size(px(look::size::CAPTION))
            .text_color(rgb(ACCENT))
            .child("saved")
    });
    let state = state.clone();
    filled_button(id, "", fill, ink, cx)
        .w_full()
        .h(px(36.))
        .px(px(10.))
        .child(
            h_flex()
                .w_full()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_left()
                        .child(term.clone()),
                )
                .children(saved)
                .child(
                    div()
                        .text_size(px(look::size::CAPTION))
                        .text_color(rgb(TEXT_MUTED))
                        .child(summary.songs.to_string()),
                ),
        )
        .on_click(move |_, _, cx| change(&state, cx, |state| state.open_sound(term.clone())))
        .into_any_element()
}

fn song_row(
    state: &Entity<LibraryState>,
    song: &SoundSong,
    row: &TrackRow,
    saved: bool,
    cx: &App,
) -> AnyElement {
    let likeness_ink = if song.has_sound {
        TEXT_SOFT
    } else {
        TEXT_MUTED
    };
    h_flex()
        .flex_none()
        .min_h(px(52.))
        .py(px(4.))
        .gap(px(14.))
        .border_t_1()
        .border_color(rgb(RAISED))
        .child(play_button(state, row, cx))
        .child(title_and_artist(row))
        .children(saved.then(|| switch(state, song, &row.title, cx)))
        .child(
            div()
                .flex_none()
                .w(px(48.))
                .text_right()
                .text_color(rgb(likeness_ink))
                .child(format!("{:.0}%", song.likeness * 100.0)),
        )
        .child(
            div()
                .flex_none()
                .w(px(44.))
                .text_right()
                .text_color(rgb(TEXT_MUTED))
                .child(row.length()),
        )
        .into_any_element()
}

/// Turns the open sound tag off or on for one song.
fn switch(state: &Entity<LibraryState>, song: &SoundSong, title: &str, cx: &App) -> AnyElement {
    let (track, is_on) = (song.track_id, song.has_sound);
    let (words, fill, ink) = if is_on {
        ("On", ACCENT, ON_ACCENT)
    } else {
        ("Off", RAISED, TEXT_MUTED)
    };
    let state = state.clone();
    filled_button(element_id("switch", track), words, fill, ink, cx)
        .w(px(56.))
        .toggled(is_on)
        .accessibility_label(format!("Sound tag on {title}"))
        .on_click(move |_, _, cx| change(&state, cx, |state| state.switch_sound(track, !is_on)))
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
        diameter: 40.0,
        icon: 14.0,
        fill,
        ink,
    }
    .render(element_id("play-sound", id), &row.title, cx)
    .on_click(move |_, _, cx: &mut App| {
        change(&state, cx, |state| {
            state.play_or_pause(id, state.sounds().order())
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

fn placeholder(words: &'static str) -> AnyElement {
    div()
        .flex_1()
        .h_full()
        .p(px(24.))
        .rounded(px(12.))
        .bg(rgb(ASIDE))
        .text_color(rgb(TEXT_MUTED))
        .child(words)
        .into_any_element()
}

fn change(state: &Entity<LibraryState>, cx: &mut App, change: impl FnOnce(&mut LibraryState)) {
    state.update(cx, |state, cx| {
        change(state);
        cx.notify();
    });
}

fn element_id(name: &str, song: TrackId) -> SharedString {
    SharedString::from(format!("{name}-{}", song.0))
}

impl Render for SoundsScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .size_full()
            .items_start()
            .gap(px(8.))
            .px(px(PAGE_MARGIN))
            .pb(px(16.))
            .child(self.render_terms(cx))
            .child(self.render_songs(cx))
    }
}
