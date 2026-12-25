use curria::{ExistingExamples, HomePlaylistEntry};
use gpui_kit::base::{Disableable as _, h_flex, v_flex};
use gpui_kit::component::button::Button;
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px, rgb,
};

use crate::look::{self, BACKGROUND, RAISED, Rgb, SELECTED, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::{LibraryState, NewTeacher, Teacher, TeacherChange, songs};
use crate::ui::controls::{filled_button, plain_button};
use crate::ui::words::section;

/// The playlists that teach a tag, with controls to add and remove them.
pub struct TeachingPlaylists {
    state: Entity<LibraryState>,
    _state_changes: Subscription,
}

impl TeachingPlaylists {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _state_changes: state_changes,
        }
    }

    /// A button that changes the state when it is pressed.
    fn button(
        &self,
        button: Button,
        change: impl Fn(&mut LibraryState) + 'static,
        cx: &mut Context<Self>,
    ) -> Button {
        button.on_click(cx.listener(move |this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                change(state);
                cx.notify();
            })
        }))
    }

    fn cancel_button(&self, words: &'static str, cx: &mut Context<Self>) -> Button {
        let button = plain_button("leave-teachers", words, TEXT_SOFT, cx);
        self.button(button, LibraryState::leave_teachers_alone, cx)
    }

    fn render_teacher(
        &self,
        teacher: &Teacher,
        is_being_removed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tag = teacher.tag.clone();
        let remove = plain_button(
            SharedString::from(format!("remove-teacher-{tag}")),
            "−",
            TEXT_MUTED,
            cx,
        )
        .accessibility_label(format!("Stop {} teaching {tag}", teacher.name()));
        let remove = self.button(
            remove,
            {
                let tag = tag.clone();
                move |state| state.start_removing_teacher(tag.clone())
            },
            cx,
        );
        v_flex()
            .border_b_1()
            .border_color(rgb(RAISED))
            .py(px(6.))
            .child(
                h_flex()
                    .gap(px(12.))
                    .min_h(px(44.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(teacher.name().to_string()))
                            .child(
                                div()
                                    .text_size(px(look::size::SMALL))
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(songs(teacher.songs)),
                            ),
                    )
                    .child(tag_badge(tag))
                    .children((teacher.joined > 0).then(|| {
                        div()
                            .text_size(px(look::size::SMALL))
                            .text_color(rgb(TEXT_SOFT))
                            .child(format!("{} added since the last update", teacher.joined))
                    }))
                    .children((!is_being_removed).then_some(remove)),
            )
            .children(is_being_removed.then(|| self.render_removing(teacher, cx)))
            .into_any_element()
    }

    fn render_removing(
        &self,
        teacher: &Teacher,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let remove = filled_button("remove-teacher", "Stop teaching", TEXT, BACKGROUND, cx);
        v_flex()
            .gap(px(12.))
            .pb(px(10.))
            .child(
                div()
                    .text_color(rgb(TEXT_SOFT))
                    .child(teacher.what_removing_does()),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(self.button(remove, LibraryState::remove_teacher, cx))
                    .child(self.cancel_button("Keep it", cx)),
            )
    }

    fn render_adding(&self, teacher: &NewTeacher, cx: &mut Context<Self>) -> AnyElement {
        match (teacher.outside, &teacher.tag, &teacher.playlist) {
            (Some(outside), Some(tag), Some(playlist)) => self
                .render_decision(outside, tag, playlist, teacher.can_be_added(), cx)
                .into_any_element(),
            _ => self.render_choices(teacher, cx).into_any_element(),
        }
    }

    fn render_choices(
        &self,
        teacher: &NewTeacher,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let playlists = state.playlists_to_teach_from();
        let tags = state.tags_without_teacher();
        let hint = state.playlists().unavailable().map_or_else(
            || {
                if playlists.is_empty() {
                    "There are no more playlists that could teach a tag.".to_string()
                } else {
                    "Which playlist?".to_string()
                }
            },
            str::to_string,
        );
        let playlists: Vec<_> = playlists
            .into_iter()
            .map(|playlist| self.render_playlist_choice(playlist, teacher, cx))
            .collect();
        let tags: Vec<_> = std::iter::once(None)
            .chain(tags.into_iter().map(Some))
            .map(|tag| self.render_tag_choice(tag, teacher, cx))
            .collect();
        let can_be_added = teacher.can_be_added();
        let (fill, ink) = if can_be_added {
            (TEXT, BACKGROUND)
        } else {
            (SELECTED, TEXT_MUTED)
        };
        let add =
            filled_button("add-teacher", "Let it teach", fill, ink, cx).disabled(!can_be_added);
        v_flex()
            .gap(px(12.))
            .child(hint)
            .child(
                v_flex()
                    .id("teaching-playlist-choices")
                    .max_h(px(240.))
                    .overflow_y_scroll()
                    .gap(px(4.))
                    .children(playlists),
            )
            .child("Which tag?")
            .child(h_flex().flex_wrap().gap(px(6.)).children(tags))
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(self.button(add, LibraryState::add_teacher, cx))
                    .child(self.cancel_button("Cancel", cx)),
            )
    }

    fn render_playlist_choice(
        &self,
        playlist: HomePlaylistEntry,
        teacher: &NewTeacher,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chosen = teacher
            .playlist
            .as_ref()
            .is_some_and(|chosen| chosen.id == playlist.id);
        let words = format!("{} · {}", playlist.path, songs(playlist.members));
        let button = choice(format!("teacher-{}", playlist.id.0), words, chosen, cx);
        self.button(
            button,
            move |state| state.choose_teaching_playlist(playlist.clone()),
            cx,
        )
        .into_any_element()
    }

    fn render_tag_choice(
        &self,
        tag: Option<String>,
        teacher: &NewTeacher,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let words = tag
            .clone()
            .unwrap_or_else(|| "A new tag named after it".into());
        let button = choice(format!("teach-{words}"), words, teacher.tag == tag, cx);
        self.button(
            button,
            move |state| state.choose_tag_to_teach(tag.clone()),
            cx,
        )
        .into_any_element()
    }

    /// The tag has songs that are not in the playlist, and the two must agree.
    fn render_decision(
        &self,
        outside: usize,
        tag: &str,
        playlist: &HomePlaylistEntry,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let path = &playlist.path;
        let add = filled_button(
            "add-songs",
            format!("Add them to {path}"),
            TEXT,
            BACKGROUND,
            cx,
        )
        .disabled(!enabled);
        let withdraw = filled_button(
            "withdraw-songs",
            format!("Take {tag} off them"),
            SELECTED,
            TEXT,
            cx,
        )
        .disabled(!enabled);
        v_flex()
            .gap(px(12.))
            .items_start()
            .child(format!(
                "{} already tagged {tag} but not in {path}. What should happen to them?",
                match outside {
                    1 => "1 song is".to_string(),
                    count => format!("{} are", songs(count)),
                }
            ))
            .child(self.button(
                add,
                |state| state.add_teacher_and(ExistingExamples::AddWhenApproved),
                cx,
            ))
            .child(
                div()
                    .text_size(px(look::size::SMALL))
                    .text_color(rgb(TEXT_MUTED))
                    .child("They keep the tag. Adding them waits for you above."),
            )
            .child(self.button(
                withdraw,
                |state| state.add_teacher_and(ExistingExamples::Withdraw),
                cx,
            ))
            .child(self.cancel_button("Cancel", cx))
    }
}

fn choice(id: String, words: String, chosen: bool, cx: &mut Context<TeachingPlaylists>) -> Button {
    let (fill, ink): (Rgb, Rgb) = if chosen {
        (TEXT, BACKGROUND)
    } else {
        (RAISED, TEXT_SOFT)
    };
    filled_button(SharedString::from(id), words, fill, ink, cx)
        .flex_none()
        .toggled(chosen)
}

fn tag_badge(tag: String) -> impl IntoElement {
    div()
        .flex_none()
        .px(px(10.))
        .py(px(4.))
        .rounded(px(7.))
        .bg(rgb(SELECTED))
        .text_size(px(look::size::SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .child(tag)
}

impl Render for TeachingPlaylists {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let change = state.sources().teacher_change().clone();
        let teachers: Vec<_> = state
            .teachers()
            .iter()
            .map(|teacher| {
                let is_being_removed = change == TeacherChange::Removing(teacher.tag.clone());
                self.render_teacher(teacher, is_being_removed, cx)
            })
            .collect();
        let below = match &change {
            TeacherChange::Adding(teacher) => self.render_adding(teacher, cx),
            _ => {
                let add = plain_button(
                    "add-teaching-playlist",
                    "+ Teach a tag from a playlist",
                    TEXT_SOFT,
                    cx,
                )
                .px_0();
                h_flex()
                    .child(self.button(add, LibraryState::start_adding_teacher, cx))
                    .into_any_element()
            }
        };
        v_flex()
            .child(section(
                "Playlists that teach a tag",
                "Songs in these playlists count as Yes for the tag. Add songs in your DJ app \
                 and Curria learns them at the next update.",
            ))
            .child(v_flex().mt(px(14.)).children(teachers))
            .child(div().mt(px(20.)).child(below))
    }
}
