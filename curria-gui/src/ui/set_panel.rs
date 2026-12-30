//! The set beside the library: the picture of the whole, and its sections
//! and songs, arranged by dragging or from the keyboard.

use std::rc::Rc;

use curria::sets::Place;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, DragMoveEvent, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, Point, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{
    self, ACCENT, BACKGROUND, BORDER, OUTLINE, SELECTED, SURFACE, TEXT, TEXT_MUTED, TEXT_SOFT,
};
use crate::state::{Landing, LibraryState, SectionView, SetSong, SetView};
use crate::track_column::TrackColumn;
use crate::ui::set_drag::{DragPreview, DraggedSection, DraggedSong};
use crate::ui::set_header::SetHeader;
use crate::ui::set_picture::SetPicture;
use crate::ui::set_size::{Measures, SET};
use crate::ui::shape::{IntensityShape, Pick};
use crate::ui::song_menu::{opens_song_menu, selected_row_marker};
use crate::ui::stacked_key::stacked_key;

pub const SET_WIDTH: f32 = 380.0;
const HANDLE: &str = "⋮⋮";
/// The narrowest main column that shows every column of the set.
pub const WIDE_ENOUGH: f32 = 900.0;
/// Room under a section's songs to drop one at its end.
const SECTION_END: f32 = 12.0;

/// The columns the set sorts by, under the names the panel gives them,
/// with the width of each, or `None` for the one that takes the rest.
fn sorts(m: Measures) -> [(TrackColumn, &'static str, Option<f32>); 6] {
    [
        (TrackColumn::Title, "Title", None),
        (TrackColumn::Tags, "Tags", Some(m.tag)),
        (TrackColumn::Shape, "Intensity", Some(m.shape)),
        (TrackColumn::Tempo, "BPM", Some(m.bpm)),
        (TrackColumn::Key, "Key", Some(m.key)),
        (TrackColumn::Length, "Length", Some(m.time)),
    ]
}

/// How strongly a hidden song's row is drawn.
const HIDDEN_OPACITY: f32 = 0.55;

pub struct SetPanel {
    state: Entity<LibraryState>,
    focus: FocusHandle,
    header: Entity<SetHeader>,
    section_name: Entity<InputState>,
    /// The section whose name is being typed over.
    renaming: Option<usize>,
    /// Too narrow for the Intensity and BPM columns.
    narrow: bool,
}

impl SetPanel {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let section_name = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&section_name, window, Self::on_section_name)
            .detach();
        Self {
            header: cx.new(|cx| SetHeader::new(state.clone(), window, cx)),
            state,
            focus: cx.focus_handle(),
            section_name,
            renaming: None,
            narrow: false,
        }
    }

    // ── Renaming a section ──────────────────────────────────────────────

    /// Leave out Intensity and BPM when the main column is under `width`.
    pub fn fit_to(&mut self, main_width: f32, cx: &mut Context<Self>) {
        let narrow = main_width < WIDE_ENOUGH;
        if narrow != self.narrow {
            self.narrow = narrow;
            cx.notify();
        }
    }

    fn start_renaming(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self
            .state
            .read(cx)
            .set_panel()
            .set()
            .and_then(|set| set.sections().get(index))
            .map(|section| section.name.clone())
        else {
            return;
        };
        self.renaming = Some(index);
        self.section_name.update(cx, |input, cx| {
            input.set_value(name, window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn on_section_name(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
            return;
        }
        let Some(index) = self.renaming.take() else {
            return;
        };
        let typed = self.section_name.read(cx).value().to_string();
        self.change(cx, |state| state.rename_section(index, &typed));
    }

    // ── Keys ────────────────────────────────────────────────────────────

    /// Up and Down select; with Option they move the song, and with
    /// Option-Shift its section. Delete takes it out; Command-Z undoes.
    /// Only while the panel itself has focus, so typing a name is typing.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            return;
        }
        let held = event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();
        let change: Box<dyn FnOnce(&mut LibraryState)> = match (key, held.alt, held.shift) {
            ("z", _, false) if held.platform => Box::new(LibraryState::undo_set_edit),
            (_, _, _) if held.platform || held.control => return,
            ("up" | "down", false, false) => {
                Box::new(move |state| state.select_song_beside(key == "down"))
            }
            ("up" | "down", true, false) => {
                Box::new(move |state| state.nudge_selected_song(key == "down"))
            }
            ("up" | "down", true, true) => {
                Box::new(move |state| state.nudge_selected_section(key == "down"))
            }
            ("backspace" | "delete", false, false) => Box::new(LibraryState::remove_selected_song),
            _ => return,
        };
        cx.stop_propagation();
        self.change(cx, change);
    }

    // ── Header ──────────────────────────────────────────────────────────

    fn render_sort_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let m = SET;
        let sorted = self.state.read(cx).set_panel().sorted();
        let narrow = self.narrow;
        let buttons = sorts(m)
            .into_iter()
            .filter(move |(column, _, _)| {
                !narrow || !matches!(column, TrackColumn::Shape | TrackColumn::Tempo)
            })
            .map(|(column, name, width)| {
                let arrow = match sorted {
                    Some(s) if s.column == column && s.descending => " ↓",
                    Some(s) if s.column == column => " ↑",
                    _ => "",
                };
                let button = div()
                    .id(SharedString::from(format!("set-sort-{name}")))
                    .min_h(px(28.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(TEXT)))
                    .child(format!("{name}{arrow}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.change(cx, |state| state.sort_set(column))
                    }));
                match width {
                    Some(width) => button.w(px(width)).flex_none(),
                    None => button.flex_1().min_w_0(),
                }
            });
        h_flex()
            .mt(px(16.))
            .gap(px(m.gap))
            .pl(px(m.handle + m.gap))
            .pr(px(m.cross + m.gap))
            .border_b_1()
            .border_color(rgb(BORDER))
            .text_size(px(look::size::CAPTION))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(rgb(TEXT_MUTED))
            .child(div().w(px(m.number)).flex_none().child("#"))
            .children(buttons)
            .into_any_element()
    }

    // ── Sections ────────────────────────────────────────────────────────

    /// `first` is the number of the section's first song in the whole set.
    fn render_section(
        &self,
        index: usize,
        first: usize,
        section: &SectionView,
        only: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let landing = self.landing(cx);
        let mut songs = v_flex();
        for (position, song) in section.songs.iter().enumerate() {
            if landing == Some(Landing::Song(Place::new(index, position))) {
                songs = songs.child(landing_line());
            }
            songs = songs.child(self.render_song(
                Place::new(index, position),
                first + position,
                song,
                cx,
            ));
        }
        let end = Place::new(index, section.songs.len());
        if landing == Some(Landing::Song(end)) {
            songs = songs.child(landing_line());
        }
        let drop_at_end = cx.listener(move |this, event: &DragMoveEvent<DraggedSong>, _, cx| {
            if event.bounds.contains(&event.event.position) {
                this.show_landing(Some(Landing::Song(end)), cx);
            }
        });
        let end_area = if section.songs.is_empty() {
            div()
                .id(("section-end", index))
                .mt(px(8.))
                .min_h(px(52.))
                .flex()
                .items_center()
                .justify_center()
                .border_2()
                .border_dashed()
                .border_color(rgb(BORDER))
                .rounded(px(10.))
                .text_color(rgb(TEXT_MUTED))
                .child("Drag songs here")
        } else {
            div().id(("section-end", index)).h(px(SECTION_END))
        };
        v_flex()
            .mt(px(SET.section_gap))
            .children((landing == Some(Landing::Section(index))).then(landing_line))
            .child(self.render_section_header(index, section, only, cx))
            .child(songs)
            .child(end_area.on_drag_move::<DraggedSong>(drop_at_end))
            .into_any_element()
    }

    fn render_section_header(
        &self,
        index: usize,
        section: &SectionView,
        only: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let m = SET;
        let name: SharedString = section.name.clone().into();
        let dragged = DraggedSection {
            index,
            name: name.clone(),
        };
        h_flex()
            .id(("section", index))
            .gap(px(8.))
            .h(px(m.row_height))
            .border_b_1()
            .border_color(rgb(BORDER))
            .cursor_grab()
            .child(handle())
            .child(
                div()
                    .id(("section-name", index))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(look::font::DISPLAY)
                    .text_size(px(m.section_name))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .cursor_text()
                    .map(|cell| {
                        if self.renaming == Some(index) {
                            cell.child(
                                Input::new(&self.section_name)
                                    .appearance(false)
                                    .aria_label("Section name"),
                            )
                        } else {
                            cell.child(name.clone())
                        }
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.start_renaming(index, window, cx)
                    })),
            )
            .child(
                div()
                    .text_color(rgb(TEXT_MUTED))
                    .child(section.count_and_minutes()),
            )
            .child(if only {
                div().w(px(m.cross)).into_any_element()
            } else {
                cross(
                    m,
                    SharedString::from(format!("remove-section-{index}")),
                    cx.listener(move |this, _, _, cx| {
                        this.change(cx, |state| state.remove_section(index))
                    }),
                )
            })
            .on_drag(dragged, |section, _, _, cx| {
                cx.new(|_| DragPreview::of(section.name.clone()))
            })
            .on_drag_move::<DraggedSong>(cx.listener(
                move |this, event: &DragMoveEvent<DraggedSong>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        this.show_landing(Some(Landing::Song(Place::new(index, 0))), cx);
                    }
                },
            ))
            .on_drag_move::<DraggedSection>(cx.listener(
                move |this, event: &DragMoveEvent<DraggedSection>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let before =
                            index + usize::from(in_lower_half(event.bounds, event.event.position));
                        this.show_landing(Some(Landing::Section(before)), cx);
                    }
                },
            ))
            .into_any_element()
    }

    // ── Songs ───────────────────────────────────────────────────────────

    fn render_song(
        &self,
        place: Place,
        number: usize,
        song: &SetSong,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let m = SET;
        let id = song.id;
        let title: SharedString = song.title().into();
        let selected = self.state.read(cx).set_panel().selected() == Some(id);
        let dragged = DraggedSong {
            id,
            title: title.clone(),
        };
        let (tag, tag_colour) = self.tag_of(song, cx);
        let artist = song.artist_line();
        let (bpm, key, length) = song
            .row
            .as_ref()
            .map(|row| {
                let bpm = row.tempo.short();
                let key = self.state.read(cx).key_lines(row.key.as_ref());
                (bpm, key, row.length())
            })
            .unwrap_or_default();
        opens_song_menu(h_flex(), id, &self.state)
            .id(("set-song", id.0 as u64))
            .gap(px(m.gap))
            .h(px(m.row_height))
            .rounded(px(6.))
            .cursor_grab()
            .hover(|style| style.bg(rgb(SURFACE)))
            .when(song.is_hidden(), |row| row.opacity(HIDDEN_OPACITY))
            .when(selected, |row| {
                row.relative()
                    .bg(rgb(SELECTED))
                    .child(selected_row_marker(id, &self.state))
            })
            .child(handle())
            .child(column(m.number, number.to_string()))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(rgb(if song.row.is_some() { TEXT } else { TEXT_MUTED }))
                            .child(title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(look::size::CAPTION))
                            .text_color(rgb(TEXT_MUTED))
                            .child(artist),
                    ),
            )
            .child(
                div().w(px(m.tag)).flex_none().child(
                    h_flex()
                        .gap(px(5.))
                        .text_size(px(m.tag_text))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(
                            div()
                                .size(px(7.))
                                .flex_none()
                                .rounded_full()
                                .bg(rgb(tag_colour)),
                        )
                        .child(div().min_w_0().truncate().child(tag)),
                ),
            )
            .when(!self.narrow, |row| {
                row.child(self.mini_shape(song, m))
                    .child(column(m.bpm, bpm))
            })
            .child(stacked_key(key, TEXT_SOFT).w(px(m.key)).truncate())
            .child(column(m.time, length))
            .child(cross(
                m,
                SharedString::from(format!("remove-song-{}", id.0)),
                cx.listener(move |this, _, _, cx| {
                    this.change(cx, |state| state.remove_from_set(id))
                }),
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus.focus(window, cx);
                this.change(cx, |state| state.select_set_song(id));
            }))
            .on_drag(dragged, |song, grabbed_at, _, cx| {
                cx.new(|_| DragPreview::beside_pointer(song.title.clone(), grabbed_at))
            })
            .on_drag_move::<DraggedSong>(cx.listener(
                move |this, event: &DragMoveEvent<DraggedSong>, _, cx| {
                    if event.bounds.contains(&event.event.position) {
                        let index = place.index
                            + usize::from(in_lower_half(event.bounds, event.event.position));
                        this.show_landing(
                            Some(Landing::Song(Place::new(place.section, index))),
                            cx,
                        );
                    }
                },
            ))
            .test_support()
            .into_any_element()
    }

    fn mini_shape(&self, song: &SetSong, m: Measures) -> AnyElement {
        let (id, state) = (song.id, self.state.clone());
        let on_pick: Pick = Rc::new(move |fraction, _, cx| {
            state.update(cx, |state, cx| {
                state.play(id, fraction, state.set_order());
                cx.notify();
            })
        });
        let shape = IntensityShape {
            song: id,
            state: self.state.clone(),
            intensity: song.row.as_ref().and_then(|row| row.intensity),
            height: m.shape_height,
            on_pick: Some(on_pick),
        };
        div()
            .w(px(m.shape))
            .h(px(m.row_height))
            .flex_none()
            .child(shape.render(SharedString::from(format!("set-shape-{}", id.0))))
            .into_any_element()
    }

    fn tag_of(&self, song: &SetSong, cx: &App) -> (String, look::Rgb) {
        match song.row.as_ref().and_then(|row| row.tags.first()) {
            Some(tag) => (
                tag.name.clone(),
                self.state.read(cx).tag_colours().of(&tag.name),
            ),
            None => ("no tag".into(), TEXT_MUTED),
        }
    }

    // ── The whole ───────────────────────────────────────────────────────

    /// The song under the pointer on the picture; a blank line of the same height otherwise.
    fn render_moment(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let words = self
            .state
            .read(cx)
            .pointed_moment()
            .map(|moment| moment.song_words())
            .unwrap_or_default();
        div()
            .h(px(20.))
            .mb(px(6.))
            .truncate()
            .text_size(px(look::size::SMALL))
            .text_color(rgb(TEXT_MUTED))
            .child(words)
    }

    fn render_set(&self, view: &SetView, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let picture = SetPicture {
            view,
            selected: state.set_panel().selected(),
            colours: state.tag_colours(),
            state: self.state.clone(),
            measures: SET,
            pointed: state.pointed_moment(),
            playing: state.playing_moment(),
        }
        .render();
        let only = view.sections.len() == 1;
        let mut first = 1;
        let mut sections = Vec::new();
        for (index, section) in view.sections.iter().enumerate() {
            sections.push(self.render_section(index, first, section, only, cx));
            first += section.songs.len();
        }
        let after_last = view.sections.len();
        v_flex()
            .child(self.header.clone())
            .child(
                div()
                    .id("set-picture")
                    .mt(px(8.))
                    .child(picture)
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        if !*hovered {
                            this.change(cx, |state| state.point_at_set(None));
                        }
                    })),
            )
            .child(self.render_moment(cx))
            .child(self.render_sort_row(cx))
            .children(sections)
            .children((self.landing(cx) == Some(Landing::Section(after_last))).then(landing_line))
            .child(
                div().mt(px(12.)).child(
                    div()
                        .id("add-section")
                        .min_h(px(36.))
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .border_1()
                        .border_color(rgb(OUTLINE))
                        .rounded(px(8.))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .child("Add a section")
                        .on_click(
                            cx.listener(|this, _, _, cx| {
                                this.change(cx, LibraryState::add_section)
                            }),
                        ),
                ),
            )
            .into_any_element()
    }

    fn landing(&self, cx: &App) -> Option<Landing> {
        self.state.read(cx).set_panel().landing()
    }

    fn show_landing(&mut self, landing: Option<Landing>, cx: &mut Context<Self>) {
        if self.landing(cx) == landing {
            return;
        }
        self.state.update(cx, |state, cx| {
            state.show_landing(landing);
            cx.notify();
        });
    }

    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }
}

fn in_lower_half(bounds: Bounds<Pixels>, position: Point<Pixels>) -> bool {
    position.y > bounds.center().y
}

/// Where a dragged song or section would land.
fn landing_line() -> AnyElement {
    div().h(px(2.)).bg(rgb(ACCENT)).into_any_element()
}

fn handle() -> impl IntoElement {
    div()
        .w(px(10.))
        .flex_none()
        .text_size(px(10.))
        .text_color(rgb(OUTLINE))
        .child(HANDLE)
}

fn column(width: f32, words: String) -> impl IntoElement {
    div()
        .w(px(width))
        .flex_none()
        .truncate()
        .text_color(rgb(TEXT_SOFT))
        .child(words)
}

fn cross(
    m: Measures,
    id: SharedString,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .w(px(m.cross))
        .h(px(m.row_height))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(TEXT_MUTED))
        .hover(|style| style.text_color(rgb(TEXT)))
        .cursor_pointer()
        .child("−")
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_click(event, window, cx)
        })
        .into_any_element()
}

impl Render for SetPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let m = SET;
        let state = self.state.read(cx);
        let body = match state.set_view() {
            Some(view) => self.render_set(&view, cx),
            _ => div()
                .text_color(rgb(TEXT_MUTED))
                .child("Opening…")
                .into_any_element(),
        };
        div()
            .id("set-panel")
            .track_focus(&self.focus)
            .key_context(crate::ui::shortcuts::OWN_KEYS)
            .capture_key_down(cx.listener(Self::on_key))
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .px(px(m.padding))
            .pt(px(24.))
            .pb(px(24.))
            .bg(rgb(BACKGROUND))
            .text_size(px(m.text))
            .text_color(rgb(TEXT))
            .child(body)
            .on_drag_move::<DraggedSong>(cx.listener(
                |this, event: &DragMoveEvent<DraggedSong>, _, cx| {
                    if !event.bounds.contains(&event.event.position) {
                        this.show_landing(None, cx);
                    }
                },
            ))
            .on_drag_move::<DraggedSection>(cx.listener(
                |this, event: &DragMoveEvent<DraggedSection>, _, cx| {
                    if !event.bounds.contains(&event.event.position) {
                        this.show_landing(None, cx);
                    }
                },
            ))
            .on_drop(cx.listener(|this, song: &DraggedSong, _, cx| {
                let id = song.id;
                this.change(cx, |state| state.drop_song(id));
            }))
            .on_drop(cx.listener(|this, section: &DraggedSection, _, cx| {
                let from = section.index;
                this.change(cx, |state| state.drop_section(from));
            }))
    }
}
