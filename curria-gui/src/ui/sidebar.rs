//! Every area on the left: Library and New songs, the user's sets and tags,
//! and Sources and Settings at the bottom. Collapses to icons.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px, rgb, svg,
};

use crate::look::{self, ACCENT, ASIDE, Rgb, SELECTED, TEXT, TEXT_MUTED};
use crate::state::{Area, LibraryState, with_thousands};
use crate::ui::assets::{DOWNLOAD, LIBRARY, NEW, PANEL, SET, SETTINGS, SOUND, SOURCES};
use crate::ui::controls::{plain_button, variant};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::transparent_black;

const WIDTH: f32 = 232.0;
const COLLAPSED_WIDTH: f32 = 64.0;
const ICON: f32 = 28.0;

/// How wide the sidebar is, collapsed or not.
pub fn width(collapsed: bool) -> f32 {
    if collapsed { COLLAPSED_WIDTH } else { WIDTH }
}

pub struct Sidebar {
    state: Entity<LibraryState>,
    _state_changes: Subscription,
}

/// One destination as the sidebar draws it.
struct Entry {
    area: Area,
    words: String,
    icon: Icon,
    count: Option<Count>,
}

/// A number beside an entry: songs waiting stand out, sizes don't.
struct Count {
    number: usize,
    waiting: bool,
}

enum Icon {
    Line(&'static str),
    Dot(Rgb),
}

/// What a heading's `+` makes.
#[derive(Clone, Copy)]
enum Make {
    Set,
    PersonalTag,
    SoundTag,
}

impl Make {
    fn label(self) -> &'static str {
        match self {
            Self::Set => "New set",
            Self::PersonalTag => "New tag",
            Self::SoundTag => "Find a sound",
        }
    }

    fn start(self, state: &mut LibraryState) {
        match self {
            Self::Set => state.create_set(),
            Self::PersonalTag => state.open_new_tag(),
            Self::SoundTag => state.open_area(Area::Sounds),
        }
    }
}

impl Sidebar {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _state_changes: state_changes,
        }
    }

    fn top(&self, cx: &App) -> Vec<Entry> {
        let state = self.state.read(cx);
        let songs = state.tracks().len();
        let waiting = state.new_songs().waiting();
        vec![
            Entry {
                count: (songs > 0).then_some(Count {
                    number: songs,
                    waiting: false,
                }),
                ..line(Area::Library, LIBRARY)
            },
            Entry {
                count: (waiting > 0).then_some(Count {
                    number: waiting,
                    waiting: true,
                }),
                ..line(Area::NewSongs, NEW)
            },
        ]
    }

    fn sets(&self, cx: &App) -> Vec<Entry> {
        self.state
            .read(cx)
            .set_entries()
            .iter()
            .map(|entry| Entry {
                words: entry.name.clone(),
                ..line(Area::Set(entry.id), SET)
            })
            .collect()
    }

    fn personal_tags(&self, cx: &App) -> Vec<Entry> {
        let state = self.state.read(cx);
        let colours = state.tag_colours();
        colours
            .names()
            .iter()
            .map(|tag| Entry {
                area: Area::PersonalTag(tag.clone()),
                words: tag.clone(),
                icon: Icon::Dot(colours.of(tag)),
                count: Some(Count {
                    number: state.tracks().count_carrying(tag),
                    waiting: false,
                }),
            })
            .collect()
    }

    fn sound_tags(&self, cx: &App) -> Vec<Entry> {
        self.state
            .read(cx)
            .saved_sound_tag_counts()
            .into_iter()
            .map(|(term, songs)| Entry {
                words: term.clone(),
                count: Some(Count {
                    number: songs,
                    waiting: false,
                }),
                ..line(Area::SoundTag(term), SOUND)
            })
            .collect()
    }

    fn row(&self, entry: Entry, collapsed: bool, cx: &mut Context<Self>) -> AnyElement {
        let open = self.state.read(cx).navigation().is_open(&entry.area);
        let id = SharedString::from(format!("sidebar-{:?}", entry.area));
        let area = entry.area.clone();
        h_flex()
            .id(id)
            .flex_none()
            .gap(px(10.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(10.))
            .cursor_pointer()
            .bg(rgb(if open { SELECTED } else { ASIDE }))
            .text_color(rgb(if open { TEXT } else { TEXT_MUTED }))
            .hover(|style| style.text_color(rgb(TEXT)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state.update(cx, |state, cx| {
                    state.open_area(area.clone());
                    cx.notify();
                })
            }))
            .child(icon(&entry.icon))
            .when(!collapsed, |row| {
                row.child(div().flex_1().min_w_0().truncate().child(entry.words))
                    .children(entry.count.map(|count| {
                        div()
                            .flex_none()
                            .text_size(px(look::size::CAPTION))
                            .text_color(rgb(if count.waiting { ACCENT } else { TEXT_MUTED }))
                            .child(with_thousands(count.number))
                    }))
            })
            .into_any_element()
    }

    /// A heading that opens the overview of its kind, with a `+` that makes one.
    fn heading(
        &self,
        words: &'static str,
        area: Option<Area>,
        make: Make,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if collapsed {
            return div()
                .flex_none()
                .h(px(1.))
                .my(px(8.))
                .bg(rgb(SELECTED))
                .into_any_element();
        }
        let open = area
            .as_ref()
            .is_some_and(|area| self.state.read(cx).navigation().is_open(area));
        let title = div()
            .id(words)
            .flex_1()
            .when_some(area, |heading, area| {
                heading
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(TEXT)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.update(cx, |state, cx| {
                            state.open_area(area.clone());
                            cx.notify();
                        })
                    }))
            })
            .child(words.to_uppercase());
        h_flex()
            .flex_none()
            .justify_between()
            .pl(px(8.))
            .pt(px(16.))
            .pb(px(4.))
            .text_size(px(look::size::CAPTION))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(if open { TEXT } else { TEXT_MUTED }))
            .child(title)
            .child(self.render_make(make, cx))
            .into_any_element()
    }

    fn render_make(&self, make: Make, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        plain_button(make.label(), "+", TEXT_MUTED, cx)
            .accessibility_label(make.label())
            .size(px(24.))
            .p_0()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state.update(cx, |state, cx| {
                    make.start(state);
                    cx.notify();
                })
            }))
    }

    fn render_toggle(&self, collapsed: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let words = if collapsed {
            "Expand sidebar"
        } else {
            "Collapse sidebar"
        };
        Button::new("sidebar-toggle")
            .custom(variant(transparent_black(), TEXT_MUTED, cx))
            .accessibility_label(words)
            .size(px(32.))
            .p_0()
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.update(cx, |state, cx| {
                    state.collapse_or_expand_sidebar();
                    cx.notify();
                })
            }))
            .child(svg().path(PANEL).size(px(18.)).text_color(rgb(TEXT_MUTED)))
    }

    fn render_brand(&self, collapsed: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        h_flex()
            .flex_none()
            .justify_between()
            .px(px(8.))
            .pb(px(16.))
            .when(!collapsed, |brand| {
                brand.child(
                    div()
                        .font_family(look::font::DISPLAY)
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(look::size::BRAND))
                        .text_color(rgb(TEXT))
                        .child("curria"),
                )
            })
            .child(self.render_toggle(collapsed, cx))
    }
}

impl Render for Sidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let collapsed = self.state.read(cx).navigation().is_collapsed();
        let rows = |entries: Vec<Entry>, this: &Self, cx: &mut Context<Self>| -> Vec<AnyElement> {
            entries
                .into_iter()
                .map(|entry| this.row(entry, collapsed, cx))
                .collect()
        };
        let top = rows(self.top(cx), self, cx);
        let sets = rows(self.sets(cx), self, cx);
        let personal = rows(self.personal_tags(cx), self, cx);
        let sounds = rows(self.sound_tags(cx), self, cx);
        let sources = self.row(line(Area::Sources, SOURCES), collapsed, cx);
        let settings = self.row(line(Area::Settings, SETTINGS), collapsed, cx);
        let models = self
            .state
            .read(cx)
            .models()
            .is_needed()
            .then(|| self.row(line(Area::Models, DOWNLOAD), collapsed, cx));
        let lists = v_flex()
            .id("sidebar-lists")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(2.))
            .child(self.heading("Sets", None, Make::Set, collapsed, cx))
            .children(sets)
            .child(self.heading(
                "Personal tags",
                Some(Area::Tags),
                Make::PersonalTag,
                collapsed,
                cx,
            ))
            .children(personal)
            .child(self.heading(
                "Sound tags",
                Some(Area::Sounds),
                Make::SoundTag,
                collapsed,
                cx,
            ))
            .children(sounds);
        v_flex()
            .flex_none()
            .h_full()
            .w(px(width(collapsed)))
            .px(px(10.))
            .py(px(18.))
            .gap(px(2.))
            .bg(rgb(ASIDE))
            .child(self.render_brand(collapsed, cx))
            .children(top)
            .child(lists)
            .child(
                v_flex()
                    .flex_none()
                    .pt(px(8.))
                    .gap(px(2.))
                    .children(models)
                    .child(sources)
                    .child(settings),
            )
    }
}

fn line(area: Area, path: &'static str) -> Entry {
    Entry {
        words: area.name(),
        area,
        icon: Icon::Line(path),
        count: None,
    }
}

fn icon(icon: &Icon) -> impl IntoElement + use<> {
    let square = div()
        .flex_none()
        .size(px(ICON))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.));
    match icon {
        Icon::Line(path) => {
            square.child(svg().path(*path).size(px(18.)).text_color(rgb(TEXT_MUTED)))
        }
        Icon::Dot(colour) => square.child(div().size(px(12.)).rounded_full().bg(rgb(*colour))),
    }
}
