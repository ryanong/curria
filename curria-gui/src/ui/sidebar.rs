//! Every area on the left: the find box, Library and New songs, the user's
//! sets in their folders and tags, and Sources and Settings at the bottom. A
//! folder on its own takes their place. Collapses to icons.

mod find_box;
mod folder_name;
mod shelf;
mod song_drop;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, TestSupportExt as _, Window, div,
    prelude::FluentBuilder as _, px, rgb, svg, transparent_black,
};

use crate::look::{self, ACCENT, ASIDE, OUTLINE, Rgb, SELECTED, TEXT, TEXT_MUTED};
use crate::state::{
    Area, FoundNames, LibraryState, ShelfRow, SidebarChoice, SidebarView, with_thousands,
};
use crate::ui::assets::{DOWNLOAD, LIBRARY, NEW, NEW_FOLDER, PANEL, SETTINGS, SOUND, SOURCES};
use crate::ui::controls::{plain_button, variant};
use crate::ui::shortcuts::OWN_KEYS;
use folder_name::Naming;
use song_drop::SongDrop;

const WIDTH: f32 = 232.0;
const COLLAPSED_WIDTH: f32 = 64.0;
const ICON: f32 = 28.0;

/// How wide the sidebar is, collapsed or not.
pub fn width(collapsed: bool) -> f32 {
    if collapsed { COLLAPSED_WIDTH } else { WIDTH }
}

pub struct Sidebar {
    state: Entity<LibraryState>,
    find: Entity<InputState>,
    folder_name: Entity<InputState>,
    naming: Option<Naming>,
    song_drop: SongDrop,
    _subscriptions: Vec<Subscription>,
}

/// One destination as the sidebar draws it.
struct Entry {
    choice: SidebarChoice,
    words: String,
    /// Smaller words under the name.
    under: Option<String>,
    icon: Icon,
    count: Option<Count>,
    indent: f32,
}

impl Entry {
    fn new(choice: SidebarChoice, words: String, icon: Icon) -> Self {
        Self {
            choice,
            words,
            under: None,
            icon,
            count: None,
            indent: 0.0,
        }
    }

    fn id(&self) -> SharedString {
        match &self.choice {
            SidebarChoice::Area(area) => format!("sidebar-{area:?}").into(),
            SidebarChoice::Folder(folder) => format!("sidebar-folder-{}", folder.0).into(),
        }
    }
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
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| InputState::new(window, cx).placeholder(find_box::HINT));
        let folder_name = cx.new(|cx| InputState::new(window, cx).placeholder("Folder name"));
        let subscriptions = vec![
            cx.observe_in(&state, window, Self::keep_find_in_step),
            cx.subscribe_in(&find, window, Self::on_find_input),
            cx.subscribe_in(&folder_name, window, Self::on_folder_name),
        ];
        Self {
            state,
            find,
            folder_name,
            naming: None,
            song_drop: SongDrop::default(),
            _subscriptions: subscriptions,
        }
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    /// Leave the sidebar's field or row, so the app-wide keys work again: the
    /// main window takes them when it hears of a change.
    fn give_back_keys(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.blur(cx);
        self.state.update(cx, |_, cx| cx.notify());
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

    fn personal_tags(&self, tags: Vec<String>, cx: &App) -> Vec<Entry> {
        let state = self.state.read(cx);
        tags.into_iter()
            .map(|tag| Entry {
                count: Some(Count {
                    number: state.tracks().count_with(&tag),
                    waiting: false,
                }),
                ..Entry::new(
                    SidebarChoice::Area(Area::PersonalTag(tag.clone())),
                    tag.clone(),
                    Icon::Dot(state.tag_colours().of(&tag)),
                )
            })
            .collect()
    }

    fn sound_tags(&self, terms: Vec<String>, cx: &App) -> Vec<Entry> {
        let counts = self.state.read(cx).saved_sound_tag_counts();
        let songs = |term: &str| counts.iter().find(|(counted, _)| counted == term);
        terms
            .into_iter()
            .map(|term| Entry {
                count: songs(&term).map(|(_, songs)| Count {
                    number: *songs,
                    waiting: false,
                }),
                ..line(Area::SoundTag(term), SOUND)
            })
            .collect()
    }

    fn rows(
        &self,
        entries: Vec<Entry>,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        entries
            .into_iter()
            .map(|entry| {
                self.row(entry, collapsed, cx)
                    .test_support()
                    .into_any_element()
            })
            .collect()
    }

    /// A row takes the keys only from the keyboard, so after a click ↑ and ↓
    /// still move through the songs.
    fn row(&self, entry: Entry, collapsed: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let state = self.state.read(cx);
        let open =
            matches!(&entry.choice, SidebarChoice::Area(area) if state.navigation().is_open(area));
        let marked = state.marked_result().as_ref() == Some(&entry.choice);
        let choice = entry.choice.clone();
        let (words, dropped_on) = (entry.words.clone(), entry.choice.clone());
        let row = h_flex()
            .id(entry.id())
            .role(Role::Button)
            .aria_label(entry.words.clone())
            .tab_index(0)
            .flex_none()
            .gap(px(10.))
            .pl(px(7. + if collapsed { 0. } else { entry.indent }))
            .pr(px(7.))
            .py(px(5.))
            .rounded(px(10.))
            .border_1()
            .border_color(if marked {
                rgb(OUTLINE).into()
            } else {
                transparent_black()
            })
            .cursor_pointer()
            .bg(rgb(if open { SELECTED } else { ASIDE }))
            .text_color(rgb(if open { TEXT } else { TEXT_MUTED }))
            .hover(|style| style.text_color(rgb(TEXT)))
            .focus_visible(|style| style.border_color(rgb(OUTLINE)))
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if matches!(event, ClickEvent::Mouse(_)) {
                    window.blur(cx);
                }
                this.change(cx, |state| state.choose_in_sidebar(choice.clone()));
            }))
            .child(icon(&entry.icon))
            .when(!collapsed, |row| {
                row.child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(entry.words))
                        .children(entry.under.map(|under| {
                            div()
                                .truncate()
                                .text_size(px(look::size::CAPTION))
                                .text_color(rgb(TEXT_MUTED))
                                .child(under)
                        })),
                )
                .children(entry.count.map(|count| {
                    div()
                        .flex_none()
                        .text_size(px(look::size::CAPTION))
                        .text_color(rgb(if count.waiting { ACCENT } else { TEXT_MUTED }))
                        .child(with_thousands(count.number))
                }))
            });
        self.takes_songs(row, &dropped_on, &words, collapsed, cx)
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
        let makes_sets = matches!(make, Make::Set);
        let heading = h_flex()
            .id(SharedString::from(format!("heading-{words}")))
            .flex_none()
            .justify_between()
            .mt(px(12.))
            .pl(px(7.))
            .py(px(3.))
            .rounded(px(10.))
            .border_1()
            .border_color(transparent_black())
            .text_size(px(look::size::CAPTION))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(if open { TEXT } else { TEXT_MUTED }))
            .child(title)
            .when(makes_sets, |heading| {
                heading.child(self.render_new_folder(cx))
            })
            .child(self.render_make(make, cx));
        if makes_sets {
            self.takes_drops(heading, None, cx)
                .test_support()
                .into_any_element()
        } else {
            heading.into_any_element()
        }
    }

    fn render_new_folder(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        Button::new("new-folder")
            .custom(variant(transparent_black(), TEXT_MUTED, cx))
            .accessibility_label("New folder")
            .flex_none()
            .size(px(24.))
            .p_0()
            .on_click(
                cx.listener(|this, _, window, cx| this.start_naming(Naming::NewFolder, window, cx)),
            )
            .child(
                svg()
                    .path(NEW_FOLDER)
                    .size(px(16.))
                    .text_color(rgb(TEXT_MUTED)),
            )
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

impl Sidebar {
    fn render_view(&self, collapsed: bool, cx: &mut Context<Self>) -> AnyElement {
        match self.state.read(cx).sidebar_view() {
            SidebarView::Folder { folder, rows } => self.render_folder(folder, rows, collapsed, cx),
            SidebarView::Results(found) => self.render_results(found, cx),
            SidebarView::Everything {
                sets,
                personal_tags,
                sound_tags,
            } => self.render_lists(sets, personal_tags, sound_tags, collapsed, cx),
        }
    }

    /// The user's sets in their folders, then their tags.
    fn render_lists(
        &self,
        sets: Vec<ShelfRow>,
        personal_tags: Vec<String>,
        sound_tags: Vec<String>,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let personal = self.personal_tags(personal_tags, cx);
        let sounds = self.sound_tags(sound_tags, cx);
        self.scrolling_list(cx)
            .child(self.heading("Sets", None, Make::Set, collapsed, cx))
            .children(self.new_folder_field(cx))
            .children(self.shelf_rows(sets, collapsed, cx))
            .child(self.heading(
                "Personal tags",
                Some(Area::Tags),
                Make::PersonalTag,
                collapsed,
                cx,
            ))
            .children(self.rows(personal, collapsed, cx))
            .child(self.heading(
                "Sound tags",
                Some(Area::Sounds),
                Make::SoundTag,
                collapsed,
                cx,
            ))
            .children(self.rows(sounds, collapsed, cx))
            .into_any_element()
    }

    /// What the typed words find, in place of the lists.
    fn render_results(&self, found: FoundNames, cx: &mut Context<Self>) -> AnyElement {
        if found.is_empty() {
            return scrolling_list()
                .child(
                    div()
                        .px(px(8.))
                        .pt(px(8.))
                        .text_color(rgb(TEXT_MUTED))
                        .child("No set or tag has that name."),
                )
                .into_any_element();
        }
        let sets = found
            .sets
            .into_iter()
            .map(|set| self.found_row(set, cx))
            .collect();
        let personal = self.personal_tags(found.personal_tags, cx);
        let sounds = self.sound_tags(found.sound_tags, cx);
        self.scrolling_list(cx)
            .children(result_group("Sets", sets))
            .children(result_group(
                "Personal tags",
                self.rows(personal, false, cx),
            ))
            .children(result_group("Sound tags", self.rows(sounds, false, cx)))
            .into_any_element()
    }

    /// Sources and Settings, and the models while they download.
    fn bottom(&self, cx: &App) -> Vec<Entry> {
        let downloading = self.state.read(cx).models().is_needed();
        downloading
            .then(|| line(Area::Models, DOWNLOAD))
            .into_iter()
            .chain([line(Area::Sources, SOURCES), line(Area::Settings, SETTINGS)])
            .collect()
    }
}

impl Render for Sidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let collapsed = state.navigation().is_collapsed();
        let in_folder = state.open_folder_id().is_some();
        let top = self.top(cx);
        let bottom = self.bottom(cx);
        v_flex()
            .key_context(OWN_KEYS)
            .flex_none()
            .h_full()
            .w(px(width(collapsed)))
            .px(px(10.))
            .py(px(18.))
            .gap(px(2.))
            .bg(rgb(ASIDE))
            .child(self.render_brand(collapsed, cx))
            .child(self.render_find(collapsed, cx))
            .when(!in_folder, |sidebar| {
                sidebar.children(self.rows(top, collapsed, cx))
            })
            .child(self.render_view(collapsed, cx))
            .when(!in_folder, |sidebar| {
                sidebar.child(
                    v_flex()
                        .flex_none()
                        .pt(px(8.))
                        .gap(px(2.))
                        .children(self.rows(bottom, collapsed, cx)),
                )
            })
    }
}

fn scrolling_list() -> Stateful<Div> {
    v_flex()
        .id("sidebar-lists")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .gap(px(2.))
}

/// Results of one kind under their name, or nothing when there are none.
fn result_group(words: &str, rows: Vec<AnyElement>) -> Vec<AnyElement> {
    if rows.is_empty() {
        return rows;
    }
    let heading = div()
        .flex_none()
        .px(px(8.))
        .pt(px(12.))
        .pb(px(4.))
        .text_size(px(look::size::CAPTION))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_MUTED))
        .child(words.to_uppercase());
    std::iter::once(heading.into_any_element())
        .chain(rows)
        .collect()
}

fn line(area: Area, path: &'static str) -> Entry {
    let words = area.name();
    Entry::new(SidebarChoice::Area(area), words, Icon::Line(path))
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
