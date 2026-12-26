use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{
    self, ACCENT, BACKGROUND, ON_ACCENT, OUTLINE, PAGE_MARGIN, SELECTED, SURFACE, TEXT, TEXT_MUTED,
    TEXT_SOFT,
};
use crate::state::{
    Area, IgnoredGenre, LibraryState, NextStep, SongCount, TagStanding, TagStatus, songs,
};
use crate::ui::controls::{filled_button, plain_button};
use crate::ui::new_tag_screen::NewTagScreen;
use crate::ui::tag_actions::TagActions;
use crate::ui::words::headline;

const BUTTON_HEIGHT: f32 = 52.0;
const ROW_PADDING: f32 = 28.0;

/// Every tag with how well curria knows it, or the tag being created.
/// Below this window width the rows leave the explanation to the panel.
const NARROW_WINDOW: f32 = 1280.0;

pub struct TagsScreen {
    /// The window is too narrow for the tags' explanations beside the panel.
    narrow: bool,
    state: Entity<LibraryState>,
    new_tag: Option<Entity<NewTagScreen>>,
    /// The tag whose panel shows beside the list; the first when none is.
    selected: Option<String>,
    actions: Entity<TagActions>,
    _state_changes: Subscription,
}

impl TagsScreen {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |this, state, cx| {
            if state.read(cx).tag_draft().is_none() {
                this.new_tag = None;
            }
            cx.notify();
        });
        Self {
            actions: cx.new(|cx| TagActions::for_tag(state.clone(), window, cx)),
            state,
            new_tag: None,
            selected: None,
            narrow: false,
            _state_changes: state_changes,
        }
    }

    /// Begin on a tag with empty inputs, whichever tag was open before.
    /// Show a new tag's first step, as the New tag button does.
    pub fn start_new_tag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_tag(LibraryState::open_new_tag, window, cx);
    }

    fn open_tag(
        &mut self,
        start: impl FnOnce(&mut LibraryState),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.update(cx, |state, cx| {
            start(state);
            cx.notify();
        });
        let state = self.state.clone();
        self.new_tag = Some(cx.new(|cx| NewTagScreen::new(state, window, cx)));
        cx.notify();
    }

    fn take_step(
        &mut self,
        step: NextStep,
        tag: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match step {
            NextStep::KeepTeaching => self.open_tag(|state| state.keep_teaching(tag), window, cx),
            NextStep::AnswerSongs | NextStep::ListenToNewFinds => {
                self.state.update(cx, |state, cx| {
                    state.open_suggestions_of(tag);
                    cx.notify();
                })
            }
        }
    }

    fn render_heading(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        h_flex()
            .flex_none()
            .flex_wrap()
            .items_end()
            .gap(px(24.))
            .px(px(ROW_PADDING))
            .pb(px(12.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(240.))
                    .child(
                        div()
                            .text_size(px(look::size::BRAND))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Your personal tags"),
                    )
                    .child(div().text_color(rgb(TEXT_MUTED)).child(
                        "Use any words you like. A song can have several, fully or partly.",
                    )),
            )
            .child(
                filled_button("new-tag", "Create a tag", TEXT, BACKGROUND, cx)
                    .h(px(BUTTON_HEIGHT))
                    .px(px(24.))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_tag(LibraryState::start_new_tag, window, cx)
                    })),
            )
    }

    fn render_next_step(
        &self,
        standing: &TagStanding,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (step, tag) = (standing.next_step, standing.tag.clone());
        let (fill, ink) = match step {
            NextStep::AnswerSongs => (ACCENT, ON_ACCENT),
            NextStep::KeepTeaching | NextStep::ListenToNewFinds => (SELECTED, TEXT),
        };
        let id = SharedString::from(format!("next-{tag}"));
        filled_button(id, step.words(), fill, ink, cx)
            .accessibility_label(format!("{} for {tag}", step.words()))
            .h(px(BUTTON_HEIGHT))
            .px(px(24.))
            .on_click(
                cx.listener(move |this, _, window, cx| {
                    this.take_step(step, tag.clone(), window, cx)
                }),
            )
    }

    fn render_tag(
        &self,
        standing: &TagStanding,
        chosen: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tag = standing.tag.clone();
        let row = h_flex()
            .id(SharedString::from(format!("tag-row-{tag}")))
            .cursor_pointer()
            .when(chosen, |row| row.border_2().border_color(rgb(TEXT_SOFT)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected = Some(tag.clone());
                cx.notify();
            }))
            .flex_none()
            .gap(px(32.))
            .px(px(ROW_PADDING))
            .rounded(px(18.));
        let (row, name_size) = match standing.status {
            TagStatus::JustStarted => (
                row.py(px(22.))
                    .border_2()
                    .border_dashed()
                    .border_color(rgb(OUTLINE)),
                look::size::TAG,
            ),
            TagStatus::StillLearning => (row.py(px(32.)).bg(rgb(SURFACE)), look::size::TAG_LARGE),
            TagStatus::Reliable => (row.py(px(22.)), look::size::TAG),
        };
        let name_size = if self.narrow {
            look::size::SECTION * 1.4
        } else {
            name_size
        };
        row.child(
            div()
                .flex_none()
                .when(!self.narrow, |name| name.w(px(280.)))
                .overflow_hidden()
                .child(headline(standing.tag.clone(), name_size)),
        )
        .when(!self.narrow, |row| row.child(render_knowledge(standing)))
        .child(render_songs(standing.songs))
        .into_any_element()
    }

    /// The chosen tag's answers, test, teaching playlist, next step and
    /// Rename and Delete.
    fn render_panel(
        &self,
        standing: &TagStanding,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let home = state.sources().home_name().unwrap_or("your library");
        let teacher = state
            .teachers()
            .into_iter()
            .find(|teacher| teacher.tag == standing.tag)
            .and_then(|teacher| teacher.playlist)
            .map(|playlist| format!("{} ({home})", playlist.path));
        let answers = [
            ("Yes", standing.songs.clear),
            ("Partly", standing.songs.partly),
            ("No", standing.songs.no),
        ];
        v_flex()
            .flex_none()
            .w(px(if self.narrow { 300. } else { 380. }))
            .gap(px(18.))
            .p(px(24.))
            .rounded(px(18.))
            .bg(rgb(SURFACE))
            .child(
                div()
                    .text_size(px(look::size::CAPTION))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(TEXT_MUTED))
                    .child("PERSONAL TAG"),
            )
            .child(headline(standing.tag.clone(), look::size::TAG))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(standing.status.words()),
            )
            .child(h_flex().gap(px(10.)).children(answers.map(|(word, count)| {
                v_flex()
                    .flex_1()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(rgb(BACKGROUND))
                    .child(div().text_color(rgb(TEXT_MUTED)).child(word))
                    .child(
                        div()
                            .text_size(px(look::size::SECTION))
                            .font_weight(FontWeight::BOLD)
                            .child(count.to_string()),
                    )
            })))
            .child(
                div()
                    .text_color(rgb(TEXT_SOFT))
                    .child(standing.explanation.clone()),
            )
            .children(teacher.map(|playlist| self.render_teacher(playlist, cx)))
            .child(
                v_flex()
                    .gap(px(8.))
                    .items_start()
                    .child(div().font_weight(FontWeight::BOLD).child("Next step"))
                    .child(self.render_next_step(standing, cx)),
            )
            .child(
                div()
                    .pt(px(16.))
                    .border_t_1()
                    .border_color(rgb(OUTLINE))
                    .child(self.actions.clone()),
            )
    }

    fn render_teacher(&self, playlist: String, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        v_flex()
            .gap(px(4.))
            .items_start()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .child("Teaching playlist"),
            )
            .child(playlist)
            .child(
                div()
                    .text_color(rgb(TEXT_MUTED))
                    .child("Its songs count as Yes."),
            )
            .child(
                plain_button("manage-teacher", "Manage", TEXT_SOFT, cx)
                    .px_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.update(cx, |state, cx| {
                            state.open_area(Area::Sources);
                            cx.notify();
                        })
                    })),
            )
    }
}

fn render_knowledge(standing: &TagStanding) -> impl IntoElement + use<> {
    v_flex()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .text_size(px(look::size::TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(standing.status.words()),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_color(rgb(TEXT_MUTED))
                .child(standing.explanation.clone()),
        )
}

/// Genres left out of the tags, so the user can see what was set aside and
/// take one back for review.
fn render_ignored_genres(
    ignored: &[IgnoredGenre],
    cx: &mut Context<TagsScreen>,
) -> Option<impl IntoElement + use<>> {
    if ignored.is_empty() {
        return None;
    }
    let rows: Vec<_> = ignored
        .iter()
        .enumerate()
        .map(|(index, genre)| render_ignored_genre(index, genre, cx))
        .collect();
    Some(
        v_flex()
            .flex_none()
            .mt(px(28.))
            .px(px(ROW_PADDING))
            .gap(px(8.))
            .max_w(px(560.))
            .child(
                div()
                    .text_size(px(look::size::TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Ignored genres"),
            )
            .child(
                div()
                    .text_color(rgb(TEXT_MUTED))
                    .child("Genres in your files that you chose not to make tags."),
            )
            .children(rows),
    )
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

fn render_songs(count: SongCount) -> impl IntoElement {
    let partly = (count.partly > 0).then(|| format!("and {} partly", count.partly));
    v_flex()
        .flex_none()
        .w(px(130.))
        .text_color(rgb(TEXT_SOFT))
        .child(songs(count.clear))
        .children(partly)
        .child(div().text_color(rgb(TEXT_MUTED)).child("tagged by you"))
}

impl Render for TagsScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.narrow = f32::from(window.viewport_size().width) < NARROW_WINDOW;
        if let Some(new_tag) = &self.new_tag {
            return new_tag.clone().into_any_element();
        }
        let standings = self.state.read(cx).tag_standings();
        let ignored = self.state.read(cx).ignored_genres();
        let chosen = standings
            .iter()
            .find(|standing| Some(&standing.tag) == self.selected.as_ref())
            .or(standings.first())
            .cloned();
        let chosen_tag = chosen.as_ref().map(|standing| standing.tag.clone());
        self.actions
            .update(cx, |actions, cx| actions.show(chosen_tag.clone(), cx));
        let rows: Vec<_> = standings
            .iter()
            .map(|standing| {
                let is_chosen = Some(&standing.tag) == chosen_tag.as_ref();
                self.render_tag(standing, is_chosen, cx)
            })
            .collect();
        let panel = chosen.map(|standing| self.render_panel(&standing, cx));
        h_flex()
            .size_full()
            .items_start()
            .gap(px(24.))
            .px(px(PAGE_MARGIN))
            .pt(px(28.))
            .child(
                v_flex()
                    .id("tags")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .pb(px(40.))
                    .gap(px(12.))
                    .child(self.render_heading(cx))
                    .children(rows)
                    .children(render_ignored_genres(&ignored, cx)),
            )
            .children(panel)
            .into_any_element()
    }
}
