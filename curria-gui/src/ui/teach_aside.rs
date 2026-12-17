//! The songs of the run beside the one being asked about. They stay in place
//! as they are answered, and clicking one asks about it.

use std::rc::Rc;

use curria::ListedTrack;
use curria::catalog::TrackId;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px, rgb,
};

use crate::look::{self, ACCENT, ASIDE, PARTLY_WORD, Rgb, SELECTED, TEXT, TEXT_MUTED};
use crate::state::{Answer, RowTag, TeachRun, TrackRow, Verdict};

const WIDTH: f32 = 320.0;
/// How far a row's highlight reaches past its words.
const ROW_INSET: f32 = 12.0;

pub type PickSong = Rc<dyn Fn(TrackId, &mut App)>;

pub fn teach_aside(run: &TeachRun, on_pick: &PickSong) -> impl IntoElement {
    let current = run.current().map(|song| song.track.id());
    let songs: Vec<_> = run
        .songs()
        .map(|(song, verdict)| song_row(song, verdict, current == Some(song.track.id()), on_pick))
        .collect();
    let short = (run.is_short() && !run.is_empty())
        .then(|| note("These are all the songs left to ask about."));
    v_flex()
        .id("teach-songs")
        .flex_none()
        .w(px(WIDTH))
        .h_full()
        .overflow_y_scroll()
        .pt(px(28.))
        .pb(px(32.))
        .px(px(24. - ROW_INSET))
        .gap(px(4.))
        .bg(rgb(ASIDE))
        .children((!run.is_empty()).then(|| heading(run.songs_left())))
        .children(short)
        .children(songs)
}

fn heading(left: usize) -> impl IntoElement {
    let words = if left == 0 {
        "None left".to_string()
    } else {
        format!("{left} left")
    };
    div()
        .flex_none()
        .px(px(ROW_INSET))
        .pb(px(8.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_MUTED))
        .child(words)
}

fn note(words: &'static str) -> impl IntoElement {
    div()
        .flex_none()
        .px(px(ROW_INSET))
        .pb(px(8.))
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .child(words)
}

/// The same height whether answered or not, so the list never shifts.
fn song_row(
    song: &ListedTrack,
    verdict: Option<Verdict>,
    is_current: bool,
    on_pick: &PickSong,
) -> impl IntoElement + use<> {
    let row = TrackRow::of(song);
    let (id, on_pick) = (row.id, on_pick.clone());
    let tags = tag_words(&row);
    let title = h_flex()
        .justify_between()
        .gap(px(16.))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(row.title),
        )
        .children(verdict.map(verdict_label));
    let about = h_flex()
        .justify_between()
        .gap(px(16.))
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .child(div().min_w_0().truncate().child(row.artist))
        .child(div().flex_none().child(tags));
    v_flex()
        .id(("teach-song", id.0 as usize))
        .flex_none()
        .px(px(ROW_INSET))
        .py(px(6.))
        .rounded(px(10.))
        .bg(rgb(if is_current { SELECTED } else { ASIDE }))
        .cursor_pointer()
        .on_click(move |_, _, cx| on_pick(id, cx))
        .child(title)
        .child(about)
}

fn tag_words(row: &TrackRow) -> String {
    if row.tags.is_empty() {
        return "no tags".into();
    }
    row.tags
        .iter()
        .map(RowTag::words)
        .collect::<Vec<_>>()
        .join(", ")
}

fn verdict_label(verdict: Verdict) -> impl IntoElement {
    let (word, colour) = verdict_word(verdict);
    div()
        .flex_none()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colour))
        .child(word)
}

pub fn verdict_word(verdict: Verdict) -> (&'static str, Rgb) {
    match verdict {
        Verdict::Answered(Answer::Yes) => ("Yes", ACCENT),
        Verdict::Answered(Answer::Partly) => ("Partly", PARTLY_WORD),
        Verdict::Answered(Answer::No) => ("No", TEXT),
        Verdict::Skipped => ("Skipped", TEXT_MUTED),
        Verdict::Unplayable => ("Can't play", TEXT_MUTED),
    }
}
