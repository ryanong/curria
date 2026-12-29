//! The selected song, shown the same way in every song list: its facts on
//! top, and below them what the area asks of it.

use std::rc::Rc;

use curria::sets::SetId;
use curria::{ListedTrack, SongDetails};
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
    rgb,
};

use crate::look::{
    self, ACCENT, ASIDE, BORDER, ON_ACCENT, ON_PARTLY, OUTLINE, PARTLY, SELECTED, TEXT, TEXT_MUTED,
    TEXT_SOFT,
};
use crate::state::{
    Answer, Area, LibraryState, Likeness, TrackRow, percent, personal_suggestions,
    sound_suggestions,
};
use crate::ui::controls::filled_button;
use crate::ui::new_songs_screen::NewSongsScreen;
use crate::ui::open_list::OpenList;
use crate::ui::shape::{IntensityShape, Pick, Progress};
use crate::ui::tempo_editor::TempoEditor;
use crate::ui::words::headline;

pub const MIN_WIDTH: f32 = 300.0;
const SHAPE_HEIGHT: f32 = 56.0;

pub struct SongDetailsView {
    state: Entity<LibraryState>,
    /// What New songs shows below the facts: its tag tiles and Confirm.
    confirming: Entity<NewSongsScreen>,
    open_list: OpenList,
    tempo: Entity<TempoEditor>,
    tag_search: Entity<InputState>,
    sound_search: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl SongDetailsView {
    pub fn new(
        state: Entity<LibraryState>,
        confirming: Entity<NewSongsScreen>,
        open_list: OpenList,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tag_search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a tag"));
        let sound_search = cx.new(|cx| InputState::new(window, cx).placeholder("Find a sound tag"));
        let subscriptions = vec![
            cx.observe(&state, |_, state, cx| {
                state.update(cx, |state, _| state.ask_for_selected_details());
                cx.notify();
            }),
            cx.subscribe(&tag_search, Self::on_search),
            cx.subscribe(&sound_search, Self::on_search),
        ];
        Self {
            tempo: cx.new(|cx| TempoEditor::new(state.clone(), window, cx)),
            state,
            confirming,
            open_list,
            tag_search,
            sound_search,
            _subscriptions: subscriptions,
        }
    }

    /// Whether the keys pressed belong to the tempo being set.
    pub fn is_setting_tempo(&self, window: &Window, cx: &App) -> bool {
        self.tempo.read(cx).has_keys(window, cx)
    }

    fn on_search(&mut self, _: Entity<InputState>, event: &InputEvent, cx: &mut Context<Self>) {
        if let InputEvent::Change = event {
            cx.notify();
        }
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    // ── The top: the same in every area ─────────────────────────────────

    fn render_facts(
        &self,
        song: &ListedTrack,
        details: Option<&SongDetails>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = TrackRow::of(song);
        let tempo = self.render_tempo(row.clone(), cx);
        let state = self.state.read(cx);
        let tags = &song.track.tags;
        let added = details.map(|details| day_of(&details.added_at));
        let genre = tags.genre.clone().unwrap_or_default();
        let why_found = state.why_found(row.id).map(|reason| reason.full.clone());
        v_flex()
            .flex_none()
            .gap(px(4.))
            .children(self.confirming_place(cx).map(|place| {
                div()
                    .text_size(px(look::size::CAPTION))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(OUTLINE))
                    .child(place)
            }))
            .child(headline(row.title.clone(), 30.0))
            .child(div().text_color(rgb(TEXT_SOFT)).child(row.artist.clone()))
            .child(self.render_shape(&row, cx))
            .child(
                div()
                    .grid()
                    .grid_cols(3)
                    .gap_x(px(16.))
                    .gap_y(px(12.))
                    .child(fact("Key", state.key_words(row.id, &row.key)))
                    .child(tempo)
                    .child(fact("Length", row.length()))
                    .child(fact(
                        "Year",
                        tags.year.map(|year| year.to_string()).unwrap_or_default(),
                    ))
                    .child(fact("Added", added.unwrap_or_default()))
                    .child(fact("From", folder_of(song.track.path()))),
            )
            .child(self.tempo.clone())
            .when(!genre.is_empty(), |facts| {
                facts.child(
                    h_flex()
                        .mt(px(8.))
                        .gap(px(4.))
                        .text_size(px(13.))
                        .text_color(rgb(TEXT_MUTED))
                        .child("Genre field:")
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(rgb(TEXT_SOFT))
                                .child(genre),
                        ),
                )
            })
            .children(why_found.map(|reason| {
                div()
                    .mt(px(4.))
                    .text_size(px(13.))
                    .text_color(rgb(TEXT_SOFT))
                    .child(reason)
            }))
            .into_any_element()
    }

    /// The tempo, which a click starts to set.
    fn render_tempo(&self, row: TrackRow, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("set-tempo")
            .role(Role::Button)
            .aria_label("Set the tempo")
            .min_w_0()
            .cursor_pointer()
            .hover(|style| style.text_color(rgb(ACCENT)))
            .child(fact("Tempo", with_unit(row.tempo_words(), "BPM")))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.tempo
                    .update(cx, |tempo, cx| tempo.start(&row, window, cx))
            }))
            .test_support()
            .into_any_element()
    }

    /// `CONFIRMING · 4 OF 12` on New songs.
    fn confirming_place(&self, cx: &App) -> Option<String> {
        let state = self.state.read(cx);
        if !state.navigation().is_open(&Area::NewSongs) {
            return None;
        }
        let queue = state.new_songs();
        let place = queue.open_place()? + 1;
        Some(format!("CONFIRMING · {place} OF {}", queue.songs().len()))
    }

    fn render_shape(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let (id, state, open_list) = (row.id, self.state.clone(), self.open_list.clone());
        let on_pick: Pick = Rc::new(move |fraction, _, cx| {
            let list = open_list.with(id, cx);
            state.update(cx, |state, cx| {
                state.play_in_details(id, fraction, list);
                cx.notify();
            })
        });
        div()
            .w_full()
            .h(px(SHAPE_HEIGHT))
            .my(px(8.))
            .child(
                IntensityShape {
                    intensity: row.intensity,
                    played: self.state.read(cx).player().playhead(id),
                    progress: Progress::Dimmed,
                    height: SHAPE_HEIGHT,
                    on_pick,
                }
                .render("details-shape"),
            )
            .into_any_element()
    }

    // ── The bottom outside New songs ────────────────────────────────────

    fn render_personal_tags(&self, song: &ListedTrack, cx: &mut Context<Self>) -> AnyElement {
        let row = TrackRow::of(song);
        let state = self.state.read(cx);
        let colours = state.tag_colours();
        let typed = self.tag_search.read(cx).value().to_string();
        let suggestions = personal_suggestions(song, colours.names(), &typed);
        let own: Vec<_> = row
            .tags
            .iter()
            .map(|tag| {
                let name = tag.name.clone();
                let fit = if tag.partly { "Partly" } else { "Yes" };
                removable(
                    SharedString::from(format!("remove-tag-{name}")),
                    format!("{name} · {fit}"),
                    Some(colours.of(&name)),
                    cx.listener(move |this, _, _, cx| {
                        let name = name.clone();
                        this.change(cx, |state| state.answer_for_selected(name, Answer::No))
                    }),
                )
            })
            .collect();
        let asked: Vec<_> = suggestions
            .iter()
            .map(|suggestion| self.render_question(suggestion, cx))
            .collect();
        section("Personal tags")
            .child(h_flex().flex_wrap().gap(px(6.)).children(own))
            .child(Input::new(&self.tag_search).aria_label("Find a personal tag"))
            .children(asked)
            .into_any_element()
    }

    fn render_question(&self, suggestion: &Likeness, cx: &mut Context<Self>) -> AnyElement {
        let buttons: Vec<_> = [
            ("No", Answer::No, BORDER, TEXT),
            ("Partly", Answer::Partly, PARTLY, ON_PARTLY),
            ("Yes", Answer::Yes, ACCENT, ON_ACCENT),
        ]
        .into_iter()
        .map(|(word, answer, fill, ink)| {
            let tag = suggestion.tag.clone();
            let id = SharedString::from(format!("{word}-{tag}"));
            filled_button(id, word, fill, ink, cx)
                .accessibility_label(format!("{word}, {tag}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let tag = tag.clone();
                    this.change(cx, |state| state.answer_for_selected(tag, answer))
                }))
        })
        .collect();
        h_flex()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(suggestion.tag.clone()),
            )
            .child(div().text_color(rgb(TEXT_MUTED)).child(suggestion.words()))
            .children(buttons)
            .into_any_element()
    }

    fn render_sound_tags(
        &self,
        details: Option<&SongDetails>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sounds = details
            .map(|details| details.sounds.as_slice())
            .unwrap_or_default();
        let typed = self.sound_search.read(cx).value().to_string();
        let own: Vec<_> = sounds
            .iter()
            .filter(|sound| sound.has_sound)
            .map(|sound| {
                let term = sound.term.clone();
                removable(
                    SharedString::from(format!("remove-sound-{term}")),
                    format!("{term} · {}", percent(sound.likeness)),
                    None,
                    cx.listener(move |this, _, _, cx| {
                        let term = term.clone();
                        this.change(cx, |state| state.switch_sound_for_selected(term, false))
                    }),
                )
            })
            .collect();
        let suggested: Vec<_> = sound_suggestions(sounds, &typed)
            .into_iter()
            .map(|sound| {
                let term = sound.term.clone();
                h_flex()
                    .id(SharedString::from(format!("add-sound-{term}")))
                    .gap(px(8.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let term = term.clone();
                        this.change(cx, |state| state.switch_sound_for_selected(term, true))
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(sound.term.clone()),
                    )
                    .child(
                        div()
                            .text_color(rgb(TEXT_MUTED))
                            .child(percent(sound.likeness)),
                    )
                    .child(div().text_color(rgb(ACCENT)).child("Add"))
                    .into_any_element()
            })
            .collect();
        section("Sound tags")
            .child(h_flex().flex_wrap().gap(px(6.)).children(own))
            .child(Input::new(&self.sound_search).aria_label("Find a sound tag"))
            .children(suggested)
            .into_any_element()
    }

    fn render_sets(&self, details: Option<&SongDetails>, cx: &mut Context<Self>) -> AnyElement {
        let places = details
            .map(|details| details.sets.as_slice())
            .unwrap_or_default();
        let rows: Vec<_> = places
            .iter()
            .map(|place| {
                let set: SetId = place.set;
                h_flex()
                    .id(SharedString::from(format!(
                        "open-set-{}-{}",
                        set.0, place.place
                    )))
                    .gap(px(8.))
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(TEXT)))
                    .text_color(rgb(TEXT_SOFT))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.change(cx, |state| state.open_set_of_selected(set))
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(place.set_name.clone()),
                    )
                    .child(
                        div()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!("{}, song {}", place.section, place.place)),
                    )
                    .into_any_element()
            })
            .collect();
        let none = places
            .is_empty()
            .then(|| div().text_color(rgb(TEXT_MUTED)).child("Not in a set yet"));
        section("Sets")
            .children(rows)
            .children(none)
            .into_any_element()
    }

    fn render_bottom(
        &self,
        song: &ListedTrack,
        details: Option<&SongDetails>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.state.read(cx).navigation().is_open(&Area::NewSongs) {
            return vec![self.confirming.clone().into_any_element()];
        }
        vec![
            self.render_personal_tags(song, cx),
            self.render_sound_tags(details, cx),
            self.render_sets(details, cx),
        ]
    }
}

impl Render for SongDetailsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = v_flex()
            .id("song-details")
            .size_full()
            .overflow_y_scroll()
            .px(px(24.))
            .py(px(24.))
            .gap(px(20.))
            .bg(rgb(ASIDE));
        let state = self.state.read(cx);
        let Some(song) = state.selected_song().cloned() else {
            return panel.child(
                div()
                    .text_color(rgb(TEXT_MUTED))
                    .child("Choose a song to see it here"),
            );
        };
        let details = state.selected_details().cloned();
        let facts = self.render_facts(&song, details.as_ref(), cx);
        let bottom = self.render_bottom(&song, details.as_ref(), cx);
        panel.child(facts).children(bottom)
    }
}

fn section(heading: &'static str) -> gpui_kit::Div {
    v_flex().flex_none().gap(px(8.)).child(
        div()
            .text_size(px(look::size::CAPTION))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(TEXT_MUTED))
            .child(heading.to_uppercase()),
    )
}

fn fact(name: &'static str, value: String) -> impl IntoElement {
    v_flex()
        .min_w_0()
        .child(
            div()
                .text_size(px(look::size::CAPTION))
                .text_color(rgb(TEXT_MUTED))
                .child(name),
        )
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(if value.is_empty() {
                    "—".into()
                } else {
                    value
                }),
        )
}

/// A pill with a cross that takes it off the song.
fn removable(
    id: SharedString,
    words: String,
    colour: Option<look::Rgb>,
    on_remove: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    h_flex()
        .flex_none()
        .gap(px(6.))
        .px(px(10.))
        .py(px(4.))
        .rounded_full()
        .bg(rgb(SELECTED))
        .text_size(px(look::size::SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .children(colour.map(|colour| div().size(px(8.)).rounded_full().bg(rgb(colour))))
        .child(words.clone())
        .child(
            div()
                .id(id)
                .cursor_pointer()
                .text_color(rgb(TEXT_MUTED))
                .hover(|style| style.text_color(rgb(TEXT)))
                .on_click(on_remove)
                .child("×"),
        )
        .into_any_element()
}

fn with_unit(value: String, unit: &str) -> String {
    if value.is_empty() {
        value
    } else {
        format!("{value} {unit}")
    }
}

/// "2026-12-19" from SQLite's "2026-12-19 10:04:00".
fn day_of(written: &str) -> String {
    written
        .split_whitespace()
        .next()
        .unwrap_or(written)
        .to_string()
}

/// The folder the file sits in.
fn folder_of(path: &str) -> String {
    std::path::Path::new(path)
        .parent()
        .and_then(|folder| folder.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}
