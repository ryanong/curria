use std::time::Duration;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, SharedString, Styled, Subscription, Task, Window, div, px, rgb,
};

use crate::look::{self, BACKGROUND, RAISED, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::{Area, LeftOut, LibraryState, Scope, SongFilter};
use crate::ui::controls::{filled_button, plain_button};

const ANY_TAG: &str = "Any tag";
/// Leaving-out chips: a dark red ground, light red words.
const LEFT_OUT_FILL: u32 = 0x3a1a17;
const LEFT_OUT_INK: u32 = 0xffc9c2;
const BOX_HEIGHT: f32 = 44.0;
/// How long the user stops typing before sounds are searched.
const TYPING_PAUSE: Duration = Duration::from_millis(300);

/// The search box with its All | Name | Feel switch, the Filters menu, and
/// what the search left out.
pub struct Toolbar {
    state: Entity<LibraryState>,
    search_input: Entity<InputState>,
    /// The search box shows the hint for beside a set.
    hinting_set: bool,
    /// There was a search when the state last changed.
    was_searching: bool,
    filters_open: bool,
    /// Too narrow for the switch inside the box: it goes under it.
    narrow: bool,
    search_after_pause: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Toolbar {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("A name, or how it sounds"));
        let subscriptions = vec![
            cx.subscribe(&search_input, Self::on_search_input),
            cx.observe_in(&state, window, Self::on_state_change),
        ];
        Self {
            state,
            search_input,
            hinting_set: false,
            was_searching: false,
            filters_open: false,
            narrow: false,
            search_after_pause: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn fit_to(&mut self, narrow: bool, cx: &mut Context<Self>) {
        if narrow != self.narrow {
            self.narrow = narrow;
            cx.notify();
        }
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input
            .update(cx, |input, cx| input.focus(window, cx));
    }

    fn on_state_change(
        &mut self,
        state: Entity<LibraryState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_searching = state.read(cx).search().is_active();
        if self.was_searching && !is_searching {
            self.empty_box(window, cx);
        }
        self.was_searching = is_searching;
        cx.notify();
    }

    /// Take out the words of a search that was cleared elsewhere, as by going
    /// to an artist.
    fn empty_box(&self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.search_input.read(cx).value().is_empty() {
            self.search_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    /// Names follow each key; sounds follow a pause or Enter.
    fn on_search_input(
        &mut self,
        input: Entity<InputState>,
        event: &InputEvent,
        cx: &mut Context<Self>,
    ) {
        let query = input.read(cx).value().to_string();
        match event {
            InputEvent::Change => {
                self.state.update(cx, |state, cx| {
                    state.type_query(query);
                    cx.notify();
                });
                self.search_after_pause = Some(self.search_sounds_after_pause(cx));
            }
            InputEvent::PressEnter { .. } => {
                self.search_after_pause = None;
                self.state.update(cx, |state, cx| {
                    state.search_for(query);
                    cx.notify();
                });
            }
            _ => {}
        }
    }

    fn search_sounds_after_pause(&self, cx: &mut Context<Self>) -> Task<()> {
        let state = self.state.downgrade();
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(TYPING_PAUSE).await;
            state
                .update(cx, |state, cx| {
                    state.search_typed_by_sound();
                    cx.notify();
                })
                .ok();
        })
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.state.update(cx, |state, cx| {
            state.clear_search();
            cx.notify();
        });
    }

    /// Take `term` out of the query and search again.
    fn stop_leaving_out(&mut self, term: &str, window: &mut Window, cx: &mut Context<Self>) {
        let query = crate::state::without_unwanted(self.state.read(cx).search().query(), term);
        self.search_input
            .update(cx, |input, cx| input.set_value(query.clone(), window, cx));
        self.state.update(cx, |state, cx| {
            state.search_for(query);
            cx.notify();
        });
    }

    /// The rounded box: the query, then All | Name | Feel.
    fn render_search_box(
        &self,
        with_scopes: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let scopes = with_scopes.then(|| self.render_scopes(cx));
        let clear = self.state.read(cx).search().is_active().then(|| {
            plain_button("clear-search", "Clear", TEXT_SOFT, cx)
                .h(px(32.))
                .on_click(cx.listener(|this, _, window, cx| this.clear_search(window, cx)))
        });
        h_flex()
            .flex_1()
            .min_w_0()
            .h(px(BOX_HEIGHT))
            .pl(px(16.))
            .pr(px(4.))
            .gap(px(4.))
            .rounded(px(BOX_HEIGHT / 2.))
            .bg(rgb(RAISED))
            .child(
                div().flex_1().min_w_0().child(
                    Styled::h(Input::new(&self.search_input), px(BOX_HEIGHT))
                        .aria_label("Search")
                        .appearance(false)
                        .px_0()
                        .text_size(px(look::size::BODY)),
                ),
            )
            .children(clear)
            .children(scopes)
    }

    fn render_scopes(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        h_flex()
            .flex_none()
            .gap(px(2.))
            .p(px(3.))
            .rounded(px(18.))
            .bg(rgb(BACKGROUND))
            .children(Scope::ALL.map(|scope| self.scope_button(scope, cx)))
    }

    fn scope_button(&self, scope: Scope, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let chosen = state.search().scope() == scope;
        let label = match scope_count(state, scope) {
            Some(count) => format!("{} {count}", scope.name()),
            None => scope.name().to_string(),
        };
        let (fill, ink) = if chosen {
            (TEXT, BACKGROUND)
        } else {
            (BACKGROUND, TEXT_SOFT)
        };
        filled_button(
            SharedString::from(format!("scope-{}", scope.name())),
            label,
            fill,
            ink,
            cx,
        )
        .h(px(32.))
        .rounded(px(16.))
        .toggled(chosen)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.choose_scope(scope);
                cx.notify();
            });
        }))
        .into_any_element()
    }

    fn render_filters_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let narrowed = {
            let tracks = self.state.read(cx).tracks();
            tracks.song_filter() != SongFilter::Every || tracks.label_filter().is_some()
        };
        let (fill, ink) = if self.filters_open || narrowed {
            (TEXT, BACKGROUND)
        } else {
            (RAISED, TEXT_SOFT)
        };
        filled_button("filters", "Filters", fill, ink, cx)
            .h(px(BOX_HEIGHT))
            .rounded(px(BOX_HEIGHT / 2.))
            .toggled(self.filters_open)
            .on_click(cx.listener(|this, _, _, cx| {
                this.filters_open = !this.filters_open;
                cx.notify();
            }))
    }

    fn render_filters(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.filters_open {
            return None;
        }
        let songs = SongFilter::ALL.map(|filter| self.song_filter_choice(filter, cx));
        Some(
            h_flex()
                .flex_wrap()
                .mt(px(10.))
                .gap(px(6.))
                .children(songs)
                .child(div().w(px(12.)))
                .children(self.render_tag_choices(cx))
                .into_any_element(),
        )
    }

    fn song_filter_choice(&self, filter: SongFilter, cx: &mut Context<Self>) -> AnyElement {
        let chosen = self.state.read(cx).tracks().song_filter() == filter;
        chip(
            SharedString::from(format!("filter-{}", filter.name())),
            filter.name().to_string(),
            chosen,
            cx,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.filter_songs(filter);
                cx.notify();
            });
        }))
        .into_any_element()
    }

    fn tag_choice(&self, tag: Option<String>, cx: &mut Context<Self>) -> AnyElement {
        let chosen = self.state.read(cx).tracks().label_filter() == tag.as_deref();
        let name = tag.clone().unwrap_or_else(|| ANY_TAG.to_string());
        chip(SharedString::from(format!("tag-{name}")), name, chosen, cx)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state.update(cx, |state, cx| {
                    state.filter_by_label(tag.clone());
                    cx.notify();
                });
            }))
            .into_any_element()
    }

    fn render_tag_choices(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tags = self.state.read(cx).tag_colours().names().to_vec();
        if tags.is_empty() {
            return Vec::new();
        }
        std::iter::once(None)
            .chain(tags.into_iter().map(Some))
            .map(|tag| self.tag_choice(tag, cx))
            .collect()
    }

    /// `Leaving out  [no vocal ×]  names with "vocal" left out · songs with vocal rank lower`.
    fn render_leaving_out(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let leaving_out = self
            .state
            .read(cx)
            .search()
            .interpretation()
            .leaving_out
            .clone();
        if leaving_out.is_empty() {
            return None;
        }
        Some(
            v_flex()
                .mt(px(10.))
                .gap(px(4.))
                .children(leaving_out.iter().map(|left| self.left_out_row(left, cx)))
                .into_any_element(),
        )
    }

    fn left_out_row(&self, left: &LeftOut, cx: &mut Context<Self>) -> AnyElement {
        let term = left.term.clone();
        let remove = plain_button(
            SharedString::from(format!("stop-leaving-out-{term}")),
            "×",
            LEFT_OUT_INK,
            cx,
        )
        .h(px(24.))
        .accessibility_label(format!("Stop leaving out {term}"))
        .on_click(cx.listener(move |this, _, window, cx| this.stop_leaving_out(&term, window, cx)));
        h_flex()
            .gap(px(8.))
            .px(px(8.))
            .text_size(px(look::size::SMALL))
            .text_color(rgb(TEXT_MUTED))
            .child("Leaving out")
            .child(
                h_flex()
                    .flex_none()
                    .pl(px(10.))
                    .rounded(px(12.))
                    .bg(rgb(LEFT_OUT_FILL))
                    .text_color(rgb(LEFT_OUT_INK))
                    .child(left.chip.clone())
                    .child(remove),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(format!("{} · {}", left.names, left.sounds)),
            )
            .into_any_element()
    }

    fn render_search_status(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.state.read(cx);
        let search = state.search();
        if !search.is_active() {
            return None;
        }
        let status = if search.found_no_embeddings() {
            "No songs can be searched by sound yet. Update in Sources first."
        } else if state.is_search_ready() {
            // Sounds arrive too soon after a pause for words about waiting.
            return None;
        } else if search.awaits_sounds() {
            "Press Return to search by sound"
        } else if search.is_pending() {
            "Searching…"
        } else {
            return None;
        };
        Some(
            div()
                .mt(px(6.))
                .px(px(8.))
                .truncate()
                .text_size(px(look::size::SMALL))
                .text_color(rgb(TEXT_MUTED))
                .child(status)
                .into_any_element(),
        )
    }
}

impl Toolbar {
    /// "Search the library" beside a set, the usual words on its own.
    fn show_placeholder(&mut self, in_set: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.hinting_set == in_set {
            return;
        }
        self.hinting_set = in_set;
        let words = if in_set {
            "Search the library"
        } else {
            "A name, or how it sounds"
        };
        self.search_input
            .update(cx, |input, cx| input.set_placeholder(words, window, cx));
    }
}

impl Render for Toolbar {
    /// Beside a set there are no Filters, and the switch shows only while
    /// searching, to leave the height to the songs.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let in_set = matches!(self.state.read(cx).navigation().current(), Area::Set(_));
        self.show_placeholder(in_set, window, cx);
        let filters = (!in_set).then(|| self.render_filters_button(cx));
        let scopes_below = in_set || self.narrow;
        let is_searching = self.state.read(cx).search().is_active();
        let shows_scopes_below = scopes_below && (is_searching || !in_set);
        v_flex()
            .flex_none()
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(self.render_search_box(!scopes_below, cx))
                    .children(filters),
            )
            .children(shows_scopes_below.then(|| div().mt(px(8.)).child(self.render_scopes(cx))))
            .children(self.render_filters(cx).filter(|_| !in_set))
            .children(self.render_leaving_out(cx))
            .children(self.render_search_status(cx))
    }
}

/// The count a scope shows: name matches on Name, sound results on Feel.
fn scope_count(state: &LibraryState, scope: Scope) -> Option<usize> {
    let search = state.search();
    if !search.is_active() {
        return None;
    }
    match scope {
        Scope::All => None,
        Scope::Name => Some(state.name_rows().len()),
        Scope::Feel => search.hits().map(|_| state.shown_tracks().len()),
    }
}

fn chip(
    id: SharedString,
    name: String,
    chosen: bool,
    cx: &App,
) -> gpui_kit::component::button::Button {
    let (fill, ink) = if chosen {
        (TEXT, BACKGROUND)
    } else {
        (RAISED, TEXT_SOFT)
    };
    filled_button(id, name, fill, ink, cx)
        .rounded(px(9.))
        .toggled(chosen)
        .font_weight(FontWeight::MEDIUM)
}
