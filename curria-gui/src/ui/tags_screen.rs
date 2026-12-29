//! The Personal tags overview: every tag on one line with how well curria
//! knows it, or the tag being created.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, TestSupportExt as _, Window, div, px, rgb, svg, transparent_black,
};

use crate::look::{
    self, ACCENT, BACKGROUND, ON_ACCENT, OUTLINE, PAGE_MARGIN, SELECTED, SURFACE, TEXT, TEXT_MUTED,
    TEXT_SOFT,
};
use crate::state::{
    Area, IgnoredGenre, LibraryState, NextStep, TagStanding, songs, with_thousands,
};
use crate::ui::assets::{FOLDED, UNFOLDED};
use crate::ui::controls::{filled_button, plain_button, variant};
use crate::ui::new_tag_screen::NewTagScreen;
use crate::ui::shortcuts::OWN_KEYS;

const ROW_PADDING: f32 = 12.0;
const COLUMN_GAP: f32 = 14.0;
const DOT: f32 = 12.0;
const SONGS_WIDTH: f32 = 56.0;
/// Room for "Just started · 12 of 50 songs".
const STATUS_WIDTH: f32 = 236.0;
/// Room for "Listen to finds".
const STEP_WIDTH: f32 = 148.0;

pub struct TagsScreen {
    state: Entity<LibraryState>,
    /// The screen of the draft with this id.
    new_tag: Option<(u64, Entity<NewTagScreen>)>,
    shows_ignored_genres: bool,
    _state_changes: Subscription,
}

impl TagsScreen {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe_in(&state, window, |this, _, window, cx| {
            this.follow_draft(window, cx);
            cx.notify();
        });
        Self {
            state,
            new_tag: None,
            shows_ignored_genres: false,
            _state_changes: state_changes,
        }
    }

    /// Whoever started the draft, it has its screen, with empty inputs. The
    /// same draft keeps its screen, and what is typed there.
    fn follow_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.state.read(cx).tag_draft_id();
        let shown = self.new_tag.as_ref().map(|(shown, _)| *shown);
        if draft == shown {
            return;
        }
        self.new_tag = draft.map(|draft| {
            let state = self.state.clone();
            (draft, cx.new(|cx| NewTagScreen::new(state, window, cx)))
        });
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    fn take_step(&self, step: NextStep, tag: String, cx: &mut Context<Self>) {
        self.change(cx, |state| match step {
            NextStep::KeepTeaching => state.keep_teaching(tag),
            NextStep::AnswerSongs | NextStep::ListenToFinds => state.open_suggestions_of(tag),
        });
    }

    /// Open the tag as the sidebar does. The row gives up the keys, so ↑ and ↓ move
    /// through them.
    fn open_tag(&self, tag: String, window: &mut Window, cx: &mut Context<Self>) {
        window.blur(cx);
        self.change(cx, |state| state.open_area(Area::PersonalTag(tag)));
    }

    fn render_heading(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        h_flex()
            .flex_none()
            .justify_between()
            .items_center()
            .px(px(ROW_PADDING))
            .pb(px(12.))
            .child(
                div()
                    .text_size(px(look::size::BRAND))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Personal tags"),
            )
            .child(
                filled_button("new-tag", "Create a tag", TEXT, BACKGROUND, cx).on_click(
                    cx.listener(|this, _, _, cx| this.change(cx, LibraryState::start_new_tag)),
                ),
            )
    }

    fn render_table(&self, standings: &[TagStanding], cx: &mut Context<Self>) -> AnyElement {
        if standings.is_empty() {
            return div()
                .px(px(ROW_PADDING))
                .text_color(rgb(TEXT_MUTED))
                .child("Use any words you like. A song can have several, fully or partly.")
                .into_any_element();
        }
        let rows: Vec<_> = standings
            .iter()
            .map(|standing| self.render_tag(standing, cx))
            .collect();
        v_flex()
            .flex_none()
            .gap(px(4.))
            .child(render_column_names())
            .children(rows)
            .into_any_element()
    }

    fn render_tag(&self, standing: &TagStanding, cx: &mut Context<Self>) -> AnyElement {
        let tag = standing.tag.clone();
        let colour = self.state.read(cx).tag_colours().of(&tag);
        let count = standing.songs.clear + standing.songs.partly;
        let status = format!("{} · {}", standing.status.words(), standing.reason);
        columns()
            .id(SharedString::from(format!("tag-row-{tag}")))
            .role(Role::Button)
            .aria_label(format!("{tag}, {}, {status}", songs(count)))
            .tab_index(0)
            .py(px(6.))
            .rounded(px(10.))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .hover(|style| style.bg(rgb(SURFACE)))
            .focus_visible(|style| style.border_color(rgb(OUTLINE)))
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .on_click(cx.listener({
                let tag = tag.clone();
                move |this, _, window, cx| this.open_tag(tag.clone(), window, cx)
            }))
            .child(
                div()
                    .flex_none()
                    .size(px(DOT))
                    .rounded_full()
                    .bg(rgb(colour)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tag),
            )
            .child(songs_column().child(with_thousands(count)))
            .child(status_column().text_color(rgb(TEXT_SOFT)).child(status))
            .child(step_column().child(self.render_next_step(standing, cx)))
            .test_support()
            .into_any_element()
    }

    fn render_next_step(
        &self,
        standing: &TagStanding,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (step, tag) = (standing.next_step, standing.tag.clone());
        let (fill, ink) = match step {
            NextStep::AnswerSongs => (ACCENT, ON_ACCENT),
            NextStep::KeepTeaching | NextStep::ListenToFinds => (SELECTED, TEXT),
        };
        let id = SharedString::from(format!("next-{tag}"));
        filled_button(id, step.words(), fill, ink, cx)
            .accessibility_label(format!("{} for {tag}", step.words()))
            .w_full()
            .px(px(8.))
            .on_click(cx.listener(move |this, _, window, cx| {
                // The row under it would open the tag's songs.
                cx.stop_propagation();
                window.blur(cx);
                this.take_step(step, tag.clone(), cx);
            }))
    }

    /// Genres left out of the tags, folded away until the user looks, who can
    /// take one back for review.
    fn render_ignored_genres(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let ignored = self.state.read(cx).ignored_genres();
        if ignored.is_empty() {
            return None;
        }
        Some(
            v_flex()
                .flex_none()
                .items_start()
                .mt(px(20.))
                .gap(px(8.))
                .child(self.render_ignored_heading(cx))
                .children(
                    self.shows_ignored_genres
                        .then(|| render_ignored_list(&ignored, cx)),
                ),
        )
    }

    fn render_ignored_heading(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (path, action) = if self.shows_ignored_genres {
            (UNFOLDED, "Hide ignored genres")
        } else {
            (FOLDED, "Show ignored genres")
        };
        Button::new("ignored-genres")
            .custom(variant(transparent_black(), TEXT, cx))
            .accessibility_label(action)
            .h(px(36.))
            .px(px(ROW_PADDING))
            .on_click(cx.listener(|this, _, _, cx| {
                this.shows_ignored_genres = !this.shows_ignored_genres;
                cx.notify();
            }))
            .child(
                h_flex()
                    .gap(px(8.))
                    .text_size(px(look::size::BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(svg().path(path).size(px(16.)).text_color(rgb(TEXT_MUTED)))
                    .child("Ignored genres"),
            )
    }
}

/// One line of the table, for a tag or the names of the columns.
fn columns() -> Div {
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(COLUMN_GAP))
        .px(px(ROW_PADDING))
}

fn songs_column() -> Div {
    div().flex_none().w(px(SONGS_WIDTH)).text_right()
}

fn status_column() -> Div {
    div().flex_none().w(px(STATUS_WIDTH)).truncate()
}

fn step_column() -> Div {
    div().flex_none().w(px(STEP_WIDTH))
}

fn render_column_names() -> impl IntoElement {
    columns()
        .text_size(px(look::size::CAPTION))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_MUTED))
        .child(div().flex_none().w(px(DOT)))
        .child(div().flex_1().min_w_0().child("TAG"))
        .child(songs_column().child("SONGS"))
        .child(status_column().child("STATUS"))
        .child(step_column())
}

fn render_ignored_list(
    ignored: &[IgnoredGenre],
    cx: &mut Context<TagsScreen>,
) -> impl IntoElement + use<> {
    let rows: Vec<_> = ignored
        .iter()
        .enumerate()
        .map(|(index, genre)| render_ignored_genre(index, genre, cx))
        .collect();
    v_flex()
        .w_full()
        .max_w(px(560.))
        .px(px(ROW_PADDING))
        .gap(px(8.))
        .child(
            div()
                .text_color(rgb(TEXT_MUTED))
                .child("Genres in your files that you chose not to make tags."),
        )
        .children(rows)
}

fn render_ignored_genre(
    index: usize,
    genre: &IgnoredGenre,
    cx: &mut Context<TagsScreen>,
) -> impl IntoElement + use<> {
    let token = genre.token.clone();
    h_flex()
        .gap(px(16.))
        .items_center()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(genre.token.clone()),
        )
        .child(
            div()
                .flex_none()
                .text_color(rgb(TEXT_MUTED))
                .child(songs(genre.songs)),
        )
        .child(
            plain_button(("unignore-genre", index), "Un-ignore", TEXT_SOFT, cx).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.state.update(cx, |state, cx| {
                        state.unignore_genre(&token);
                        cx.notify();
                    })
                }),
            ),
        )
}

impl Render for TagsScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((_, new_tag)) = &self.new_tag {
            return new_tag.clone().into_any_element();
        }
        let standings = self.state.read(cx).tag_standings();
        v_flex()
            .id("tags")
            .key_context(OWN_KEYS)
            .size_full()
            .overflow_y_scroll()
            .px(px(PAGE_MARGIN - ROW_PADDING))
            .pt(px(28.))
            .pb(px(40.))
            .child(self.render_heading(cx))
            .child(self.render_table(&standings, cx))
            .children(self.render_ignored_genres(cx))
            .into_any_element()
    }
}
