mod actions;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Subscription,
    Window, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{self, BACKGROUND, PAGE_MARGIN, TEXT};
use crate::state::{Area, LibraryState, Notice};
use crate::ui::import_review_screen::ImportReviewScreen;
use crate::ui::job_bar::JobBar;
use crate::ui::library_screen::LibraryScreen;
use crate::ui::models_screen::ModelsScreen;
use crate::ui::new_songs_list::NewSongsList;
use crate::ui::new_songs_screen::NewSongsScreen;
use crate::ui::open_list::OpenList;
use crate::ui::player_bar::PlayerBar;
use crate::ui::settings_screen::SettingsScreen;
use crate::ui::shortcuts::MAIN_WINDOW;
use crate::ui::sidebar::{self, Sidebar};
use crate::ui::song_details::{self, SongDetailsView};
use crate::ui::sounds_screen::SoundsScreen;
use crate::ui::sources_screen::SourcesScreen;
use crate::ui::tag_songs::TagSongs;
use crate::ui::tags_screen::TagsScreen;
use crate::ui::teach_screen::TeachScreen;

/// The narrowest the main column gets with the song details beside it.
const MAIN_MIN_WIDTH: f32 = 380.0;

/// A set needs room for the library to add from and the set itself; on a
/// narrower window it leaves out the song details.
const SET_MAIN_WIDTH: f32 = 300.0 + crate::ui::set_panel::SET_WIDTH;

pub struct MainWindow {
    state: Entity<LibraryState>,
    sidebar: Entity<Sidebar>,
    job_bar: Entity<JobBar>,
    library: Entity<LibraryScreen>,
    new_songs: Entity<NewSongsScreen>,
    new_songs_list: Entity<NewSongsList>,
    tag_songs: Entity<TagSongs>,
    open_list: OpenList,
    details: Entity<SongDetailsView>,
    tags: Entity<TagsScreen>,
    sounds: Entity<SoundsScreen>,
    teach: Entity<TeachScreen>,
    sources: Entity<SourcesScreen>,
    settings: Entity<SettingsScreen>,
    models: Entity<ModelsScreen>,
    import_review: Entity<ImportReviewScreen>,
    player: Entity<PlayerBar>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl MainWindow {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![cx.observe_in(&state, window, Self::on_state_change)];
        state.update(cx, |state, _| state.load_library());
        let job_bar = cx.new(|cx| JobBar::new(state.clone(), cx));
        let new_songs = cx.new(|cx| NewSongsScreen::new(state.clone(), window, cx));
        let sounds = cx.new(|cx| SoundsScreen::new(state.clone(), window, cx));
        let import_review =
            cx.new(|cx| ImportReviewScreen::new(state.clone(), sounds.clone(), window, cx));
        let library = cx.new(|cx| LibraryScreen::new(state.clone(), window, cx));
        let tag_songs = cx.new(|cx| TagSongs::new(state.clone(), window, cx));
        let open_list = OpenList {
            state: state.clone(),
            library: library.clone(),
            tag_songs: tag_songs.clone(),
        };
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            sidebar: cx.new(|cx| Sidebar::new(state.clone(), cx)),
            new_songs_list: cx.new(|cx| NewSongsList::new(state.clone(), cx)),
            tag_songs,
            details: cx.new(|cx| {
                SongDetailsView::new(
                    state.clone(),
                    new_songs.clone(),
                    open_list.clone(),
                    window,
                    cx,
                )
            }),
            open_list,
            new_songs,
            sources: cx.new(|cx| SourcesScreen::new(state.clone(), job_bar.clone(), window, cx)),
            settings: cx.new(|cx| SettingsScreen::new(state.clone(), window, cx)),
            job_bar,
            models: cx.new(|cx| ModelsScreen::new(state.clone(), cx)),
            library,
            tags: cx.new(|cx| TagsScreen::new(state.clone(), window, cx)),
            sounds,
            import_review,
            teach: cx.new(|cx| TeachScreen::new(state.clone(), cx)),
            player: cx.new(|cx| PlayerBar::new(state.clone(), window, cx)),
            state,
            focus,
            _subscriptions: subscriptions,
        }
    }

    fn on_state_change(
        &mut self,
        state: Entity<LibraryState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let notices = state.update(cx, |state, _| state.take_notices());
        for notice in notices {
            window.push_notification(notification(notice), cx);
        }
        if state.read(cx).teaching().is_some() {
            self.teach
                .update(cx, |teach, cx| teach.take_keys(window, cx));
        } else if state.read(cx).navigation().current() == &Area::ImportReview {
            self.import_review
                .update(cx, |review, cx| review.take_keys(window, cx));
        } else if state.read(cx).is_reviewing() && state.read(cx).selected_song().is_some() {
            self.new_songs
                .update(cx, |new_songs, cx| new_songs.take_keys(window, cx));
        } else if !self.focus.contains_focused(window, cx) {
            // A screen that held the keys has gone; the app-wide keys need focus here.
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// The main column of the open area.
    fn main(&self, area: &Area) -> AnyElement {
        match area {
            Area::Library | Area::Set(_) => self.library.clone().into_any_element(),
            Area::NewSongs => self.new_songs_list.clone().into_any_element(),
            Area::Tags => self.tags.clone().into_any_element(),
            Area::PersonalTag(_) | Area::SoundTag(_) => self.tag_songs.clone().into_any_element(),
            Area::Sounds => self.sounds.clone().into_any_element(),
            Area::Sources => self.sources.clone().into_any_element(),
            Area::Settings => self.settings.clone().into_any_element(),
            Area::Models => self.models.clone().into_any_element(),
            Area::ImportReview => self.import_review.clone().into_any_element(),
        }
    }

    /// A running job stays in sight, with its Stop button, wherever the user goes.
    fn job_in_progress(&self, open: &Area, cx: &App) -> Option<AnyElement> {
        let running = self.state.read(cx).running_job().is_some();
        (running && open != &Area::Sources).then(|| {
            div()
                .px(px(PAGE_MARGIN))
                .pt(px(12.))
                .child(self.job_bar.clone())
                .into_any_element()
        })
    }

    /// The main column and, for an area that lists songs, the song details
    /// beside it. On a narrow window the details go below.
    fn render_content(&self, open: &Area, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let main = div()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(self.main(open));
        if matches!(open, Area::Set(_)) {
            let width = self.content_width(window, cx);
            self.fit_tables(width, cx);
        }
        if !open.lists_songs() {
            return main.size_full().into_any_element();
        }
        let width = self.content_width(window, cx);
        let details_width = (width / 3.0).max(song_details::MIN_WIDTH);
        let main_width = width - details_width;
        let in_set = matches!(open, Area::Set(_));
        let main_needs = if in_set {
            SET_MAIN_WIDTH
        } else {
            MAIN_MIN_WIDTH
        };
        let side_by_side = main_width >= main_needs;
        self.fit_tables(if side_by_side { main_width } else { width }, cx);
        if in_set && !side_by_side {
            return main.size_full().into_any_element();
        }
        let details = div().min_h_0().child(self.details.clone());
        if side_by_side {
            h_flex()
                .size_full()
                .items_stretch()
                .child(main.w(px(main_width)).flex_none().h_full())
                .child(details.w(px(details_width)).flex_none().h_full())
                .into_any_element()
        } else {
            v_flex()
                .size_full()
                .child(main.flex_1().w_full())
                .child(details.flex_1().w_full().min_w_0())
                .into_any_element()
        }
    }

    fn content_width(&self, window: &Window, cx: &App) -> f32 {
        let collapsed = self.state.read(cx).navigation().is_collapsed();
        f32::from(window.viewport_size().width) - sidebar::width(collapsed)
    }

    /// Song tables lay out their columns for the room the main column has.
    fn fit_tables(&self, main: f32, cx: &mut Context<Self>) {
        let table = main - 2.0 * PAGE_MARGIN;
        self.tag_songs
            .update(cx, |songs, cx| songs.fit_to(table, cx));
        self.library
            .update(cx, |library, cx| library.fit_to(table, cx));
        self.new_songs_list
            .update(cx, |list, cx| list.fit_to(table, cx));
    }

    fn render_areas(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let open = self.state.read(cx).navigation().current().clone();
        let content = self.render_content(&open, window, cx);
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .child(self.sidebar.clone())
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .children(self.job_in_progress(&open, cx))
                            .child(div().flex_1().min_h_0().child(content)),
                    ),
            )
            .child(self.player.clone())
            .into_any_element()
    }
}

fn notification(notice: Notice) -> Notification {
    match notice {
        Notice::Info(message) => Notification::info(message),
        Notice::Error(message) => Notification::error(message),
    }
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let teaching = self.state.read(cx).teaching().is_some();
        let frame = v_flex().track_focus(&self.focus).key_context(MAIN_WINDOW);
        self.answer_actions(frame, cx)
            .size_full()
            .bg(rgb(BACKGROUND))
            .font_family(look::font::BODY)
            .text_size(px(look::size::BODY))
            .text_color(rgb(TEXT))
            .on_mouse_move(cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()))
            .on_scroll(cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()))
            .capture_any_mouse_down(
                cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()),
            )
            .capture_key_down(cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()))
            .map(|frame| {
                if teaching {
                    frame.child(self.teach.clone())
                } else {
                    frame.child(self.render_areas(window, cx))
                }
            })
    }
}

impl Focusable for MainWindow {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
