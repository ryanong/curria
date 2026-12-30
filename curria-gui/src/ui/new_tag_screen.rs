use std::time::Duration;

use curria::HomePlaylistEntry;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled, Subscription, Task, Window, div, px, rgb,
};

use crate::look::{
    self, ACCENT, BACKGROUND, BORDER, ON_ACCENT, OUTLINE, PAGE_MARGIN, RAISED, SELECTED, TEXT,
    TEXT_MUTED, TEXT_SOFT,
};
use crate::state::{Answer, LibraryState, TagDraft, TagStep, TeachWay, songs};
use crate::ui::controls::{filled_button, plain_button, progress_bar};
use crate::ui::new_tag_songs::closest_songs;
use crate::ui::words::headline;
use crate::workers::ClosestSongs;

/// How long the user stops typing before their description is searched for.
const TYPING_PAUSE: Duration = Duration::from_millis(400);
const MAIN_BUTTON_HEIGHT: f32 = 56.0;
const PROBLEM: look::Rgb = 0xffb59c;

/// Names a tag, teaches it, and says what happens next.
pub struct NewTagScreen {
    state: Entity<LibraryState>,
    name: Entity<InputState>,
    description: Entity<InputState>,
    search_after_pause: Option<Task<()>>,
    /// Held by the song list, so number keys answer the selected song.
    songs_focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl NewTagScreen {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Tag name"));
        let description = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Describe it, like you would to a friend")
        });
        let first = match state.read(cx).tag_draft().map(TagDraft::step) {
            Some(TagStep::Teaching) => &description,
            _ => &name,
        };
        first.update(cx, |input, cx| input.focus(window, cx));
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&name, window, Self::on_name_input),
            cx.subscribe(&description, Self::on_description_input),
        ];
        Self {
            state,
            name,
            description,
            search_after_pause: None,
            songs_focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    fn on_name_input(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => self.change(cx, LibraryState::typing_tag_name),
            InputEvent::PressEnter { .. } => self.accept_name(window, cx),
            _ => {}
        }
    }

    fn accept_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.name.read(cx).value().to_string();
        self.change(cx, |state| state.name_tag(&typed));
        let accepted = self
            .state
            .read(cx)
            .tag_draft()
            .is_some_and(|draft| draft.step() == TagStep::Teaching);
        if accepted {
            self.description
                .update(cx, |input, cx| input.focus(window, cx));
        }
    }

    fn on_description_input(
        &mut self,
        _: Entity<InputState>,
        event: &InputEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                self.search_after_pause = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(TYPING_PAUSE).await;
                    this.update(cx, |this, cx| this.search(cx)).ok();
                }));
            }
            InputEvent::PressEnter { .. } => {
                self.search_after_pause = None;
                self.search(cx);
            }
            _ => {}
        }
    }

    /// Keys reach the list only while it, not the description, has focus.
    fn on_songs_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let pressed = event.keystroke.key.clone();
        let mut answered = false;
        self.change(cx, |state| answered = state.press_key_for_tag(&pressed));
        if answered {
            cx.stop_propagation();
        }
    }

    fn search(&self, cx: &mut Context<Self>) {
        let description = self.description.read(cx).value().to_string();
        self.change(cx, |state| state.describe_tag(&description));
    }

    // ── Name ────────────────────────────────────────────────────────────

    /// The same screen as teaching, with the name to give first and the rest
    /// waiting on it.
    fn render_naming(&self, draft: &TagDraft, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .max_w(px(900.))
            .mt(px(8.))
            .child(
                Styled::h(Input::new(&self.name), px(96.))
                    .aria_label("Tag name")
                    .px(px(24.))
                    .rounded(px(16.))
                    .border_color(rgb(OUTLINE))
                    .font_family(look::font::DISPLAY)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(look::size::TAG_NAME_INPUT))
                    .line_height(px(look::size::TAG_NAME_INPUT * 1.2)),
            )
            .children(draft.problem().map(|problem| {
                div()
                    .mt(px(10.))
                    .text_color(rgb(PROBLEM))
                    .child(problem.to_string())
            }))
            .child(
                div()
                    .mt(px(12.))
                    .text_size(px(look::size::TITLE))
                    .text_color(rgb(TEXT_SOFT))
                    .child(
                        "A feeling, a moment in the night, a kind of crowd. Name it, then \
                         describe it in your words: curria finds the closest songs.",
                    ),
            )
            .child(
                h_flex().mt(px(24.)).child(
                    main_button("accept-name", "Describe it".into(), true, cx)
                        .on_click(cx.listener(|this, _, window, cx| this.accept_name(window, cx))),
                ),
            )
            .children(
                existing_tags(self.state.read(cx).tag_colours().names())
                    .map(|words| div().mt(px(36.)).text_color(rgb(TEXT_MUTED)).child(words)),
            )
            .into_any_element()
    }

    // ── Teach ───────────────────────────────────────────────────────────

    fn render_teaching(&self, draft: &TagDraft, cx: &mut Context<Self>) -> AnyElement {
        let body = match draft.way() {
            TeachWay::Describe => self.render_describing(draft, cx),
            TeachWay::Playlist => self.render_playlists(draft, cx),
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .child(div().mt(px(8.)).mb(px(16.)).child(headline(
                format!("What does {} sound like?", draft.tag()),
                46.0,
            )))
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(40.))
                    .children((!draft.exists()).then(|| self.render_ways(draft, cx)))
                    .children(
                        (draft.way() == TeachWay::Describe)
                            .then(|| self.render_progress(draft, cx)),
                    ),
            )
            .child(body)
            .child(self.render_finish(draft, cx))
            .into_any_element()
    }

    fn render_ways(&self, draft: &TagDraft, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ways = [
            ("Describe it", TeachWay::Describe),
            ("Use a playlist", TeachWay::Playlist),
        ];
        let buttons: Vec<_> = ways
            .into_iter()
            .map(|(words, way)| {
                let chosen = draft.way() == way;
                let (fill, ink) = if chosen {
                    (TEXT, BACKGROUND)
                } else {
                    (RAISED, TEXT_SOFT)
                };
                filled_button(words, words, fill, ink, cx)
                    .toggled(chosen)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.change(cx, |state| state.teach_by(way))
                    }))
            })
            .collect();
        h_flex().flex_none().gap(px(6.)).children(buttons)
    }

    fn render_progress(&self, draft: &TagDraft, cx: &App) -> impl IntoElement + use<> {
        let needed = self.state.read(cx).yes_needed_for(draft.tag());
        let yes = draft.count(Answer::Yes);
        let (count, hint) = if yes < needed {
            (
                format!("{yes} Yes of {needed} to be reliable"),
                if draft.can_create() {
                    "You can create it now."
                } else {
                    "Each Yes counts. You don't need to fill it now."
                },
            )
        } else {
            (
                songs(yes),
                "Enough for Curria to check how well it knows this tag.",
            )
        };
        v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(8.))
            .child(
                h_flex()
                    .justify_between()
                    .gap(px(16.))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(count),
                    )
                    .child(div().truncate().text_color(rgb(TEXT_MUTED)).child(hint)),
            )
            .child(progress_bar(draft.progress(needed)))
    }

    fn render_describing(&self, draft: &TagDraft, cx: &mut Context<Self>) -> AnyElement {
        let hint = if draft.is_searching() {
            "Looking for the closest songs…".to_string()
        } else if *draft.closest() == ClosestSongs::NoneHeard {
            "No songs can be searched yet. Update in Sources first.".to_string()
        } else if *draft.closest() == ClosestSongs::UnreadableWords {
            "These words cannot be searched by sound. Try describing it in English.".to_string()
        } else if draft.shown_songs().is_empty() {
            "Say how it sounds, and the closest songs in your library are listed here.".to_string()
        } else {
            format!(
                "Closest songs in your library. Listen, then say whether each one is {}. \
                 Skip any you aren't sure about.",
                draft.tag()
            )
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .child(
                Styled::h(Input::new(&self.description), px(60.))
                    .aria_label("Describe how it sounds")
                    .flex_none()
                    .mt(px(16.))
                    .px(px(20.))
                    .rounded(px(14.))
                    .border_color(rgb(OUTLINE))
                    .text_size(px(look::size::DESCRIPTION))
                    .line_height(px(look::size::DESCRIPTION * 1.4)),
            )
            .child(
                div()
                    .flex_none()
                    .mt(px(14.))
                    .mb(px(6.))
                    .text_color(rgb(TEXT_MUTED))
                    .child(hint),
            )
            .child(
                div()
                    .id("closest-songs")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_focus(&self.songs_focus)
                    .on_key_down(cx.listener(Self::on_songs_key))
                    .child(closest_songs(&self.state, draft, &self.songs_focus, cx)),
            )
            .into_any_element()
    }

    fn render_playlists(&self, draft: &TagDraft, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let unavailable = state.playlists().unavailable().map(str::to_string);
        let playlists = state.playlists_to_teach_from();
        let hint = match unavailable {
            Some(reason) => reason,
            None if playlists.is_empty() => {
                "There are no playlists in your library that could teach a tag.".into()
            }
            None => "Already have a playlist of these? Every song in it counts as a Yes, \
                     including songs you add later."
                .into(),
        };
        let buttons: Vec<_> = playlists
            .into_iter()
            .map(|playlist| self.render_playlist(playlist, draft, cx))
            .collect();
        v_flex()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex_none()
                    .mt(px(16.))
                    .mb(px(6.))
                    .text_color(rgb(TEXT_MUTED))
                    .child(hint),
            )
            .child(
                v_flex()
                    .id("playlists-to-teach-from")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap(px(8.))
                    .children(buttons),
            )
            .into_any_element()
    }

    fn render_playlist(
        &self,
        playlist: HomePlaylistEntry,
        draft: &TagDraft,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chosen = draft
            .playlist()
            .is_some_and(|chosen| chosen.id == playlist.id);
        h_flex()
            .id(SharedString::from(format!("teach-from-{}", playlist.id.0)))
            .flex_none()
            .min_h(px(64.))
            .gap(px(16.))
            .px(px(20.))
            .border_2()
            .border_color(rgb(if chosen { ACCENT } else { BORDER }))
            .rounded(px(14.))
            .cursor_pointer()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(playlist.path.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(rgb(TEXT_MUTED))
                    .child(songs(playlist.members)),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let playlist = playlist.clone();
                this.change(cx, |state| state.choose_playlist_for_tag(playlist))
            }))
            .into_any_element()
    }

    fn render_finish(&self, draft: &TagDraft, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let words = if draft.is_saving() {
            "Saving…".into()
        } else if draft.exists() {
            "Save answers".into()
        } else {
            "Create tag".into()
        };
        let change_name = (!draft.exists()).then(|| {
            plain_button("change-name", "Change the name", TEXT_SOFT, cx).on_click(
                cx.listener(|this, _, _, cx| this.change(cx, LibraryState::change_tag_name)),
            )
        });
        h_flex()
            .flex_none()
            .mt(px(20.))
            .gap(px(24.))
            .child(
                main_button("create-tag", words, draft.can_create(), cx).on_click(
                    cx.listener(|this, _, _, cx| this.change(cx, LibraryState::create_tag)),
                ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(TEXT_SOFT))
                    .child(tally(draft)),
            )
            .children(change_name)
    }

    // ── Created ─────────────────────────────────────────────────────────

    fn render_created(&self, draft: &TagDraft, cx: &mut Context<Self>) -> AnyElement {
        let needed = self.state.read(cx).examples_needed();
        let bar = draft.playlist().is_none().then(|| {
            div()
                .mt(px(36.))
                .mb(px(8.))
                .child(progress_bar(draft.progress(needed)))
        });
        centred_step()
            .child(headline(draft.created_headline(), look::size::HEADLINE))
            .child(
                div()
                    .mt(px(12.))
                    .max_w(px(620.))
                    .text_size(px(20.))
                    .text_color(rgb(TEXT_SOFT))
                    .child(draft.created_result()),
            )
            .children(bar)
            .child(
                div()
                    .mt(px(8.))
                    .max_w(px(620.))
                    .text_color(rgb(TEXT_MUTED))
                    .child(draft.what_comes_next(needed)),
            )
            .child(
                h_flex()
                    .mt(px(36.))
                    .gap(px(12.))
                    .child(
                        main_button("teach-more", "Teach it more".into(), true, cx).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.change(cx, LibraryState::teach_tag_more)
                            }),
                        ),
                    )
                    .child(
                        large(filled_button(
                            "to-tags",
                            "Go to your tags",
                            SELECTED,
                            TEXT,
                            cx,
                        ))
                        .on_click(
                            cx.listener(|this, _, _, cx| this.change(cx, LibraryState::leave_tag)),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn render_step_line(
        &self,
        draft: &TagDraft,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let step = match draft.step() {
            TagStep::Teaching if draft.exists() => format!("Teaching {}", draft.tag()),
            TagStep::Naming | TagStep::Teaching => "New personal tag".to_string(),
            TagStep::Created => "Saved".to_string(),
        };
        let leave_words = if draft.step() == TagStep::Naming && !draft.has_unsaved_answers() {
            "Cancel"
        } else {
            "Finish later"
        };
        let leave = (draft.step() != TagStep::Created).then(|| {
            plain_button("leave-tag", leave_words, ACCENT, cx)
                .disabled(draft.is_saving())
                .on_click(cx.listener(|this, _, _, cx| this.change(cx, LibraryState::leave_tag)))
        });
        h_flex()
            .flex_none()
            .min_h(px(44.))
            .justify_between()
            .text_color(rgb(TEXT_MUTED))
            .child(step)
            .children(leave)
    }
}

impl Render for NewTagScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        let Some(draft) = state.read(cx).tag_draft().cloned() else {
            return div().into_any_element();
        };
        let step = match draft.step() {
            TagStep::Naming => self.render_naming(&draft, cx),
            TagStep::Teaching => self.render_teaching(&draft, cx),
            TagStep::Created => self.render_created(&draft, cx),
        };
        v_flex()
            .size_full()
            .px(px(PAGE_MARGIN))
            .pt(px(20.))
            .pb(px(20.))
            .child(self.render_step_line(&draft, cx))
            .child(step)
            .into_any_element()
    }
}

fn centred_step() -> gpui_kit::Div {
    v_flex().flex_1().min_h_0().justify_center().max_w(px(900.))
}

fn main_button(id: &'static str, words: String, enabled: bool, cx: &App) -> Button {
    let (fill, ink) = if enabled {
        (ACCENT, ON_ACCENT)
    } else {
        (RAISED, TEXT_MUTED)
    };
    large(filled_button(id, words, fill, ink, cx)).disabled(!enabled)
}

fn large(button: Button) -> Button {
    button
        .h(px(MAIN_BUTTON_HEIGHT))
        .px(px(28.))
        .rounded(px(12.))
        .text_size(px(look::size::TITLE))
}

fn existing_tags(names: &[String]) -> Option<String> {
    let (last, others) = names.split_last()?;
    Some(if others.is_empty() {
        format!("You already have {last}.")
    } else {
        format!("You already have {} and {last}.", others.join(", "))
    })
}

fn tally(draft: &TagDraft) -> String {
    match (draft.way(), draft.playlist()) {
        (TeachWay::Playlist, Some(playlist)) => format!("Learning from {}", playlist.path),
        (TeachWay::Playlist, None) => "Pick a playlist".into(),
        (TeachWay::Describe, _) if draft.can_create() || draft.is_saving() => {
            draft.answers_in_words()
        }
        (TeachWay::Describe, _) => "Say Yes or Partly to at least one song".into(),
    }
}
