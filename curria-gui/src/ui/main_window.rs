use gpui_kit::base::v_flex;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{self, BACKGROUND, PAGE_MARGIN, TEXT};
use crate::state::{Area, LibraryState, Notice};
use crate::ui::job_bar::JobBar;
use crate::ui::library_screen::LibraryScreen;
use crate::ui::nav_bar::NavBar;
use crate::ui::new_songs_screen::NewSongsScreen;
use crate::ui::player_bar::PlayerBar;
use crate::ui::sounds_screen::SoundsScreen;
use crate::ui::sources_screen::SourcesScreen;
use crate::ui::tags_screen::TagsScreen;
use crate::ui::teach_screen::TeachScreen;

pub struct MainWindow {
    state: Entity<LibraryState>,
    nav_bar: Entity<NavBar>,
    job_bar: Entity<JobBar>,
    library: Entity<LibraryScreen>,
    new_songs: Entity<NewSongsScreen>,
    tags: Entity<TagsScreen>,
    sounds: Entity<SoundsScreen>,
    teach: Entity<TeachScreen>,
    sources: Entity<SourcesScreen>,
    player: Entity<PlayerBar>,
    _subscriptions: Vec<Subscription>,
}

impl MainWindow {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![cx.observe_in(&state, window, Self::on_state_change)];
        state.update(cx, |state, _| {
            state.refresh_tracks();
            state.refresh_playlists();
            state.refresh_readiness();
            state.open_latest_set();
            state.refresh_sources();
        });
        let job_bar = cx.new(|cx| JobBar::new(state.clone(), cx));
        Self {
            nav_bar: cx.new(|cx| NavBar::new(state.clone(), cx)),
            sources: cx.new(|cx| SourcesScreen::new(state.clone(), job_bar.clone(), window, cx)),
            job_bar,
            library: cx.new(|cx| LibraryScreen::new(state.clone(), window, cx)),
            new_songs: cx.new(|cx| NewSongsScreen::new(state.clone(), window, cx)),
            tags: cx.new(|cx| TagsScreen::new(state.clone(), cx)),
            sounds: cx.new(|cx| SoundsScreen::new(state.clone(), window, cx)),
            teach: cx.new(|cx| TeachScreen::new(state.clone(), cx)),
            player: cx.new(|cx| PlayerBar::new(state.clone(), window, cx)),
            state,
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
        } else if state.read(cx).is_reviewing() {
            self.new_songs
                .update(cx, |new_songs, cx| new_songs.take_keys(window, cx));
        }
        cx.notify();
    }

    fn area(&self, area: Area) -> AnyElement {
        match area {
            Area::Library => self.library.clone().into_any_element(),
            Area::NewSongs => self.new_songs.clone().into_any_element(),
            Area::Tags => self.tags.clone().into_any_element(),
            Area::Sounds => self.sounds.clone().into_any_element(),
            Area::Sources => self.sources.clone().into_any_element(),
        }
    }

    /// A running job stays in sight, with its Stop button, wherever the user goes.
    fn job_in_progress(&self, open: Area, cx: &App) -> Option<AnyElement> {
        let running = self.state.read(cx).running_job().is_some();
        (running && open != Area::Sources).then(|| {
            div()
                .px(px(PAGE_MARGIN))
                .pb(px(8.))
                .child(self.job_bar.clone())
                .into_any_element()
        })
    }

    fn render_areas(&self, window: Div, cx: &App) -> Div {
        let open = self.state.read(cx).navigation().current();
        window
            .child(self.nav_bar.clone())
            .children(self.job_in_progress(open, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.area(open)),
            )
            // The New songs screen has a player of its own.
            .when(open != Area::NewSongs, |window| {
                window.child(self.player.clone())
            })
    }
}

fn notification(notice: Notice) -> Notification {
    match notice {
        Notice::Info(message) => Notification::info(message),
        Notice::Error(message) => Notification::error(message),
    }
}

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let teaching = self.state.read(cx).teaching().is_some();
        v_flex()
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
            .map(|window| {
                if teaching {
                    window.child(self.teach.clone())
                } else {
                    self.render_areas(window, cx)
                }
            })
    }
}
