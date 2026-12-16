use gpui_kit::base::v_flex;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, div, px, rgb,
};

use crate::look::{self, BACKGROUND, PAGE_MARGIN, TEXT};
use crate::state::{Area, LibraryState, Notice};
use crate::ui::candidate_panel::CandidatePanel;
use crate::ui::job_bar::JobBar;
use crate::ui::library_screen::LibraryScreen;
use crate::ui::nav_bar::NavBar;
use crate::ui::player_bar::PlayerBar;
use crate::ui::playlists_panel::PlaylistsPanel;

pub struct MainWindow {
    state: Entity<LibraryState>,
    nav_bar: Entity<NavBar>,
    job_bar: Entity<JobBar>,
    library: Entity<LibraryScreen>,
    candidates: Entity<CandidatePanel>,
    playlists: Entity<PlaylistsPanel>,
    player: Entity<PlayerBar>,
    _subscriptions: Vec<Subscription>,
}

impl MainWindow {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![cx.observe_in(&state, window, Self::on_state_change)];
        state.update(cx, |state, _| {
            state.refresh_tracks();
            state.refresh_playlists();
        });
        Self {
            nav_bar: cx.new(|cx| NavBar::new(state.clone(), cx)),
            job_bar: cx.new(|cx| JobBar::new(state.clone(), cx)),
            library: cx.new(|cx| LibraryScreen::new(state.clone(), window, cx)),
            candidates: cx.new(|cx| CandidatePanel::new(state.clone(), window, cx)),
            playlists: cx.new(|cx| PlaylistsPanel::new(state.clone(), window, cx)),
            player: cx.new(|cx| PlayerBar::new(state.clone(), window, cx)),
            state,
            _subscriptions: subscriptions,
        }
    }

    fn on_state_change(&mut self, state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) {
        let notices = state.update(cx, |state, _| state.take_notices());
        for notice in notices {
            window.push_notification(notification(notice), cx);
        }
        cx.notify();
    }

    /// The panels the app already had, until each area's own screen replaces them.
    fn area(&self, area: Area) -> AnyElement {
        match area {
            Area::Library => self.library.clone().into_any_element(),
            Area::NewSongs => on_page(self.candidates.clone()),
            Area::Tags => on_page(self.playlists.clone()),
            Area::Sources => on_page(self.job_bar.clone()),
        }
    }

    /// A running job stays in sight, with its Cancel button, wherever the user goes.
    fn job_in_progress(&self, open: Area, cx: &App) -> Option<AnyElement> {
        let running = self.state.read(cx).running_job().is_some();
        (running && open != Area::Sources).then(|| on_page(self.job_bar.clone()))
    }
}

/// Line a panel up with the page. The panels already have 8px of their own.
fn on_page(panel: impl IntoElement) -> AnyElement {
    div().px(px(PAGE_MARGIN - 8.0)).child(panel).into_any_element()
}

fn notification(notice: Notice) -> Notification {
    match notice {
        Notice::Info(message) => Notification::info(message),
        Notice::Error(message) => Notification::error(message),
    }
}

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.state.read(cx).navigation().current();
        v_flex()
            .size_full()
            .bg(rgb(BACKGROUND))
            .font_family(look::font::BODY)
            .text_size(px(look::size::BODY))
            .text_color(rgb(TEXT))
            .on_mouse_move(cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()))
            .on_scroll(cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()))
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()))
            .capture_key_down(cx.listener(|this, _, _, cx| this.state.read(cx).user_is_active()))
            .child(self.nav_bar.clone())
            .children(self.job_in_progress(open, cx))
            .child(div().flex_1().min_h_0().overflow_hidden().child(self.area(open)))
            .child(self.player.clone())
    }
}
