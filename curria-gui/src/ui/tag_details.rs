//! What a personal tag's page says under its name: how well the tag is known,
//! its answers, the test behind that and the playlist that teaches it.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, div, px, rgb,
};

use crate::look::{TEXT_MUTED, TEXT_SOFT};
use crate::state::{Area, LibraryState, SongCount, TagStanding, Teacher, with_thousands};
use crate::ui::controls::plain_button;

pub fn render_tag_details(
    standing: &TagStanding,
    state: &Entity<LibraryState>,
    cx: &App,
) -> impl IntoElement + use<> {
    let status = standing.status.words();
    let answers = answers(standing.songs);
    let teacher = teacher_of(&standing.tag, state.read(cx));
    v_flex()
        .mt(px(6.))
        .gap(px(2.))
        .child(
            h_flex()
                .id("tag-standing")
                .role(Role::Group)
                .aria_label(format!("{status}. {answers}. {}", standing.explanation))
                .flex_wrap()
                .gap_x(px(12.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(status))
                .child(div().text_color(rgb(TEXT_SOFT)).child(answers))
                .test_support(),
        )
        .child(
            div()
                .text_color(rgb(TEXT_MUTED))
                .child(standing.explanation.clone()),
        )
        .children(teacher.map(|playlist| render_teacher(playlist, state, cx)))
}

fn answers(songs: SongCount) -> String {
    format!(
        "Yes {} · Partly {} · No {}",
        with_thousands(songs.clear),
        with_thousands(songs.partly),
        with_thousands(songs.no)
    )
}

/// The playlist that teaches the tag, with the home it is in.
fn teacher_of(tag: &str, state: &LibraryState) -> Option<String> {
    let teachers = state.teachers();
    let teacher = teachers.iter().find(|teacher| teacher.tag == tag)?;
    Some(name_with_home(teacher, state.sources().home_name()))
}

fn name_with_home(teacher: &Teacher, home: Option<&str>) -> String {
    match home.filter(|_| teacher.playlist.is_some()) {
        Some(home) => format!("{} ({home})", teacher.name()),
        None => teacher.name().to_string(),
    }
}

fn render_teacher(
    playlist: String,
    state: &Entity<LibraryState>,
    cx: &App,
) -> impl IntoElement + use<> {
    let words = format!("Teaching playlist: {playlist}. Its songs count as Yes.");
    let state = state.clone();
    h_flex()
        .id("teaching-playlist")
        .role(Role::Group)
        .aria_label(words.clone())
        .gap(px(12.))
        .child(div().min_w_0().text_color(rgb(TEXT_MUTED)).child(words))
        .child(
            plain_button("manage-teacher", "Manage", TEXT_SOFT, cx)
                .flex_none()
                .h(px(28.))
                .px(px(6.))
                .on_click(move |_, _, cx| {
                    state.update(cx, |state, cx| {
                        state.open_area(Area::Sources);
                        cx.notify();
                    })
                }),
        )
        .test_support()
}
