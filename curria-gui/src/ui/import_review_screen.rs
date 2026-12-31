//! The import review: playlists, then genres, then sounds, one page each.

use curria::catalog::TrackId;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FocusHandle, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Subscription, Window, div, px, rgb,
};

use crate::look::{
    self, ACCENT, BACKGROUND, ON_ACCENT, PAGE_MARGIN, RAISED, SELECTED, SURFACE, TEXT, TEXT_MUTED,
    TEXT_SOFT,
};
use crate::state::{ImportReview, LibraryState, ReviewItem, ReviewStep, SongOrder, UseAs, counted};
use crate::ui::controls::{filled_button, plain_button};
use crate::ui::sound_line_view::SoundLineView;
use crate::ui::sounds_screen::SoundsScreen;
use crate::ui::words::headline;

/// Songs of the selected item listed beside the table.
const SONGS_LISTED: usize = 60;

/// Characters of a song's name that fit the side panel.
const NAME_FITS: usize = 34;

pub struct ImportReviewScreen {
    state: Entity<LibraryState>,
    sounds: Entity<SoundsScreen>,
    sound_line: Entity<SoundLineView>,
    focus: FocusHandle,
    filter: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl ImportReviewScreen {
    pub fn new(
        state: Entity<LibraryState>,
        sounds: Entity<SoundsScreen>,
        sound_line: Entity<SoundLineView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter playlists"));
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&filter, window, Self::on_filter),
        ];
        Self {
            state,
            sounds,
            sound_line,
            focus: cx.focus_handle(),
            filter,
            _subscriptions: subscriptions,
        }
    }

    fn on_filter(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::Change = event {
            let words = input.read(cx).value().to_string();
            self.review(cx, |review| review.set_filter(&words));
        }
    }

    /// Hear the number keys, unless something on the screen already does.
    pub fn take_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.filter.read(cx).focus_handle(cx).is_focused(window) {
            return;
        }
        let held = event.keystroke.modifiers;
        if held.platform || held.control || held.alt || event.is_held {
            return;
        }
        let key = event.keystroke.key.clone();
        let mut pressed = false;
        self.review(cx, |review| pressed = review.press(&key));
        if pressed {
            cx.stop_propagation();
        }
    }

    fn review(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut ImportReview)) {
        self.state.update(cx, |state, cx| {
            state.change_import_review(change);
            cx.notify();
        });
    }

    fn render_steps(&self, step: ReviewStep) -> impl IntoElement + use<> {
        let steps = [
            (ReviewStep::Playlists, "1 Crates or sets"),
            (ReviewStep::Genres, "2 Genres"),
            (ReviewStep::Sounds, "3 Sounds"),
        ];
        let current = steps
            .iter()
            .position(|(each, _)| *each == step)
            .unwrap_or(0);
        h_flex()
            .gap(px(24.))
            .children(steps.iter().enumerate().map(|(index, (_, name))| {
                let (words, ink) = match index.cmp(&current) {
                    std::cmp::Ordering::Less => (format!("✓ {name}"), TEXT_MUTED),
                    std::cmp::Ordering::Equal => (name.to_string(), ACCENT),
                    std::cmp::Ordering::Greater => (name.to_string(), TEXT_MUTED),
                };
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(ink))
                    .child(words)
            }))
    }

    fn render_intro(&self, step: ReviewStep) -> impl IntoElement + use<> {
        let (title, words) = match step {
            ReviewStep::Playlists => (
                "Your playlists: crates or sets?",
                "Crates become personal tags curria learns from and uses to tag new music. Sets \
                 stay in order. Press 1, 2 or 3 and the next one is picked.",
            ),
            ReviewStep::Genres => (
                "Genres in your songs",
                "Some of these you typed yourself. Train the ones that are yours; the rest are \
                 ignored and remembered. Press 1 or 2.",
            ),
            ReviewStep::Sounds => (
                "Tag songs by how they sound",
                "Describe an instrument, a voice, a beat or a texture. You’ll hear which songs \
                 fit before anything is tagged. Nothing to teach.",
            ),
        };
        v_flex()
            .gap(px(12.))
            .child(headline(title.into(), look::size::TAG))
            .child(
                div()
                    .max_w(px(620.))
                    .text_color(rgb(TEXT_SOFT))
                    .child(words),
            )
    }

    fn render_row(
        &self,
        index: usize,
        item: &ReviewItem,
        review: &ImportReview,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = review.selected_index() == index;
        let choices = review.choices().iter().map(|&choice| {
            let chosen = item.choice == Some(choice);
            let (fill, ink) = if chosen {
                (TEXT, BACKGROUND)
            } else {
                (RAISED, TEXT_MUTED)
            };
            filled_button(
                SharedString::from(format!("use-{index}-{}", choice.name())),
                choice.name(),
                fill,
                ink,
                cx,
            )
            .accessibility_label(format!("{}: {}", item.name, choice.name()))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.review(cx, |review| review.choose(index, choice))
            }))
        });
        let too_few = review.too_few(item).map(|words| {
            div()
                .text_size(px(look::size::SMALL))
                .text_color(rgb(ACCENT))
                .child(format!("{words} songs to learn from"))
        });
        h_flex()
            .id(SharedString::from(format!("review-item-{index}")))
            .gap(px(16.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(10.))
            .when_selected(selected)
            .on_click(
                cx.listener(move |this, _, _, cx| this.review(cx, |review| review.select(index))),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(item.name.clone()))
                    .children(too_few),
            )
            .child(
                div()
                    .w(px(80.))
                    .text_right()
                    .text_color(rgb(TEXT_MUTED))
                    .child(item.songs.len().to_string()),
            )
            .child(h_flex().gap(px(6.)).children(choices))
            .into_any_element()
    }

    fn render_table(
        &self,
        review: &ImportReview,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let rows: Vec<_> = review
            .shown()
            .into_iter()
            .map(|index| self.render_row(index, &review.items()[index], review, cx))
            .collect();
        let filter = (review.step() == ReviewStep::Playlists).then(|| {
            h_flex().pb(px(8.)).child(
                Input::new(&self.filter)
                    .aria_label("Filter playlists")
                    .w(px(320.))
                    .h(px(40.)),
            )
        });
        let ignore_all = (review.step() == ReviewStep::Genres).then(|| {
            plain_button("ignore-all-genres", "Ignore all undecided", TEXT_MUTED, cx)
                .px_0()
                .on_click(cx.listener(|this, _, _, cx| this.review(cx, ImportReview::ignore_all)))
        });
        v_flex()
            .gap(px(4.))
            .children(filter)
            .children(ignore_all.map(|button| h_flex().pb(px(8.)).child(button)))
            .children(rows)
    }

    fn render_aside(
        &self,
        review: &ImportReview,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tags = review.chosen(UseAs::TrainTag);
        let sets = review.chosen(UseAs::Set);
        let summary = v_flex()
            .gap(px(6.))
            .child(small_title("Selected so far".into()))
            .child(div().child(format!("Train tags · {}", tags.len())))
            .children(names(&tags))
            .child(div().child(format!("Sets · {}", sets.len())))
            .children(names(&sets));
        let songs = review.selected().map(|item| self.render_songs(item, cx));
        v_flex()
            .w(px(320.))
            .flex_none()
            .overflow_hidden()
            .gap(px(28.))
            .p(px(24.))
            .rounded(px(16.))
            .bg(rgb(SURFACE))
            .child(summary)
            .children(songs)
    }

    /// The selected item's songs; a click plays one.
    fn render_songs(&self, item: &ReviewItem, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shown = &item.songs[..item.songs.len().min(SONGS_LISTED)];
        let list = SongOrder::from(shown);
        let tracks = self.state.read(cx).tracks();
        let rows: Vec<_> = shown
            .iter()
            .map(|&song| (song, song_name(tracks.find(song).map(|t| &t.track))))
            .collect();
        let buttons: Vec<_> = rows
            .into_iter()
            .map(|(song, name)| self.render_song(song, name, list.clone(), cx))
            .collect();
        v_flex()
            .gap(px(4.))
            .items_start()
            .child(small_title(item.name.clone()))
            .child(
                div()
                    .text_color(rgb(TEXT_MUTED))
                    .child(counted(item.songs.len(), "song")),
            )
            .children(buttons)
    }

    fn render_song(
        &self,
        song: TrackId,
        name: String,
        list: SongOrder,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let TrackId(number) = song;
        plain_button(
            SharedString::from(format!("play-{number}")),
            name.clone(),
            TEXT_SOFT,
            cx,
        )
        .px_0()
        .accessibility_label(format!("Play {name}"))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.play(song, 0.0, list.clone());
                cx.notify();
            })
        }))
    }

    fn render_footer(
        &self,
        review: &ImportReview,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let step = review.step();
        let back = (step != ReviewStep::Playlists).then(|| {
            filled_button("review-back", "Back", RAISED, TEXT, cx)
                .on_click(cx.listener(|this, _, _, cx| this.review(cx, ImportReview::back)))
        });
        let forward = match step {
            ReviewStep::Playlists => {
                filled_button("review-next", "Next: genres", ACCENT, ON_ACCENT, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.review(cx, ImportReview::next)))
            }
            ReviewStep::Genres => {
                filled_button("review-next", "Next: sounds", ACCENT, ON_ACCENT, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.review(cx, ImportReview::next)))
            }
            ReviewStep::Sounds => filled_button(
                "review-finish",
                self.state
                    .read(cx)
                    .import_finish_words()
                    .unwrap_or_default(),
                ACCENT,
                ON_ACCENT,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.update(cx, |state, cx| {
                    state.finish_import_review();
                    cx.notify();
                })
            })),
        };
        h_flex().gap(px(12.)).children(back).child(forward)
    }
}

fn song_name(track: Option<&curria::catalog::Track>) -> String {
    let Some(track) = track else {
        return "A song".into();
    };
    let title = track
        .tags
        .title
        .clone()
        .unwrap_or_else(|| track.source.path.clone());
    let name = match &track.tags.artist {
        Some(artist) => format!("{title} · {artist}"),
        None => title,
    };
    shortened(name)
}

fn shortened(name: String) -> String {
    if name.chars().count() <= NAME_FITS {
        return name;
    }
    let kept: String = name.chars().take(NAME_FITS - 1).collect();
    format!("{}…", kept.trim_end())
}

fn names(names: &[&str]) -> Option<impl IntoElement + use<>> {
    (!names.is_empty()).then(|| div().text_color(rgb(TEXT_MUTED)).child(names.join(", ")))
}

fn small_title(words: String) -> impl IntoElement {
    div()
        .text_size(px(look::size::SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_MUTED))
        .child(words.to_uppercase())
}

trait WhenSelected {
    fn when_selected(self, selected: bool) -> Self;
}

impl<E: Styled> WhenSelected for E {
    fn when_selected(self, selected: bool) -> Self {
        if selected {
            self.bg(rgb(SELECTED))
        } else {
            self
        }
    }
}

use gpui_kit::Styled;

impl Render for ImportReviewScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(review) = self.state.read(cx).import_review().cloned() else {
            return div()
                .p(px(PAGE_MARGIN))
                .text_color(rgb(TEXT_MUTED))
                .child("Looking at your music library…")
                .into_any_element();
        };
        if self.state.read(cx).sound_line().is_some() {
            // The whole page, as its songs need the room.
            return div()
                .size_full()
                .track_focus(&self.focus)
                .child(self.sound_line.clone())
                .into_any_element();
        }
        let step = review.step();
        let body = if step == ReviewStep::Sounds {
            self.sounds.clone().into_any_element()
        } else {
            h_flex()
                .items_start()
                .gap(px(32.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.render_table(&review, cx)),
                )
                .child(self.render_aside(&review, cx))
                .into_any_element()
        };
        v_flex()
            .id("import-review")
            .size_full()
            .overflow_y_scroll()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::on_key))
            .px(px(PAGE_MARGIN))
            .py(px(28.))
            .gap(px(24.))
            .child(self.render_steps(step))
            .child(self.render_intro(step))
            .child(body)
            .child(self.render_footer(&review, cx))
            .into_any_element()
    }
}
