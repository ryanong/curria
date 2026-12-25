use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, SharedString, Styled, Subscription, Window, div, px, rgb,
};

use crate::look::{self, BACKGROUND, BORDER, RAISED, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::{Area, LibraryState};
use crate::ui::controls::{filled_button, plain_button};

const ANY_TAG: &str = "Any tag";
const HINT: &str =
    "Use your own words, and a minus for what you don't want, like -vocals or -STILL.";

/// The search box, what the search found, and the tag filter.
pub struct Toolbar {
    state: Entity<LibraryState>,
    search_input: Entity<InputState>,
    /// The search box shows the hint for beside a set.
    hinting_set: bool,
    _subscriptions: Vec<Subscription>,
}

impl Toolbar {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Anything"));
        let subscriptions = vec![
            cx.subscribe(&search_input, Self::on_search_input),
            cx.observe(&state, |_, _, cx| cx.notify()),
        ];
        Self {
            state,
            search_input,
            hinting_set: false,
            _subscriptions: subscriptions,
        }
    }

    pub fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input
            .update(cx, |input, cx| input.focus(window, cx));
    }

    fn on_search_input(
        &mut self,
        input: Entity<InputState>,
        event: &InputEvent,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::PressEnter { .. } = event {
            let query = input.read(cx).value().to_string();
            self.state.update(cx, |state, cx| {
                state.search_for(query);
                cx.notify();
            });
        }
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.state.update(cx, |state, cx| {
            state.clear_search();
            cx.notify();
        });
    }

    fn render_search_box(&self) -> impl IntoElement + use<> {
        div()
            .mt_1()
            .pb(px(6.))
            .border_b_2()
            .border_color(rgb(BORDER))
            .child(
                Styled::h(Input::new(&self.search_input), px(look::size::SEARCH * 1.3))
                    .aria_label("Search")
                    .appearance(false)
                    .px_0()
                    .font_family(look::font::DISPLAY)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(look::size::SEARCH))
                    .line_height(px(look::size::SEARCH * 1.2)),
            )
    }

    fn tag_choice(&self, tag: Option<String>, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = self.state.read(cx).tracks().label_filter() == tag.as_deref();
        let (fill, ink) = if chosen {
            (TEXT, BACKGROUND)
        } else {
            (RAISED, TEXT_SOFT)
        };
        let name = tag.clone().unwrap_or_else(|| ANY_TAG.to_string());
        filled_button(
            SharedString::from(format!("tag-{name}")),
            name,
            fill,
            ink,
            cx,
        )
        .rounded(px(9.))
        .toggled(chosen)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.filter_by_label(tag.clone());
                cx.notify();
            });
        }))
    }

    fn render_tag_choices(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tags = self.state.read(cx).tag_colours().names().to_vec();
        if tags.is_empty() {
            return Vec::new();
        }
        std::iter::once(None)
            .chain(tags.into_iter().map(Some))
            .map(|tag| self.tag_choice(tag, cx).into_any_element())
            .collect()
    }

    /// What the latest search looked for and left out, under the box.
    fn render_interpretation(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let understood = self.state.read(cx).search().interpretation();
        if understood.is_empty() {
            return None;
        }
        let looking_for = understood
            .looking_for
            .clone()
            .map(|words| understood_row("Looking for", words));
        let leaving_out = understood
            .leaving_out
            .iter()
            .map(|words| understood_row("Leaving out", words.clone()));
        Some(
            v_flex()
                .mt(px(8.))
                .gap(px(4.))
                .children(looking_for)
                .children(leaving_out)
                .into_any_element(),
        )
    }

    fn render_search_status(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let search = self.state.read(cx).search();
        if !search.is_active() {
            return None;
        }
        let status = if search.is_pending() {
            "Searching…".to_string()
        } else if search.found_no_embeddings() {
            "No songs can be searched yet. Update in Sources first.".to_string()
        } else {
            format!(
                "{} songs for \"{}\"",
                self.state.read(cx).shown_tracks().len(),
                search.query()
            )
        };
        Some(
            h_flex()
                .min_w_0()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(TEXT_MUTED))
                        .child(status),
                )
                .child(
                    plain_button("clear-search", "Clear", TEXT_SOFT, cx)
                        .on_click(cx.listener(|this, _, window, cx| this.clear_search(window, cx))),
                )
                .into_any_element(),
        )
    }
}

impl Toolbar {
    /// "Search the library" beside a set, "Anything" on its own.
    fn show_placeholder(&mut self, in_set: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.hinting_set == in_set {
            return;
        }
        self.hinting_set = in_set;
        let words = if in_set { "Search the library" } else { "Anything" };
        self.search_input
            .update(cx, |input, cx| input.set_placeholder(words, window, cx));
    }

    /// Beside a set: one plain search box, no hint or tag filter.
    fn render_compact(&self, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .flex_none()
            .child(
                div()
                    .px(px(12.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .child(
                        Styled::h(Input::new(&self.search_input), px(40.))
                            .aria_label("Search the library")
                            .appearance(false)
                            .px_0(),
                    ),
            )
            .children(self.render_search_status(cx))
            .into_any_element()
    }
}

impl Render for Toolbar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let in_set = matches!(self.state.read(cx).navigation().current(), Area::Set(_));
        self.show_placeholder(in_set, window, cx);
        if in_set {
            return self.render_compact(cx);
        }
        v_flex()
            .flex_none()
            .child(div().truncate().text_color(rgb(TEXT_MUTED)).child(HINT))
            .child(self.render_search_box())
            .children(self.render_interpretation(cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .mt(px(14.))
                    .gap(px(6.))
                    .text_color(rgb(TEXT))
                    .children(self.render_tag_choices(cx))
                    .child(div().flex_1())
                    .children(self.render_search_status(cx)),
            )
            .into_any_element()
    }
}

/// `Looking for   warm tribal drums`.
fn understood_row(label: &'static str, words: String) -> impl IntoElement {
    h_flex()
        .gap(px(12.))
        .text_size(px(look::size::SMALL))
        .child(
            div()
                .w(px(96.))
                .flex_none()
                .text_color(rgb(TEXT_MUTED))
                .child(label),
        )
        .child(div().min_w_0().truncate().child(words))
}
