//! The whole set as one picture: each song as wide as it is long, drawn
//! by its intensity, with its tag's colour beneath.

use std::rc::Rc;

use curria::catalog::TrackId;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Entity, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _,
    div, prelude::FluentBuilder as _, px, relative, rgb,
};

use crate::look::{self, OUTLINE, TEXT, TEXT_MUTED};
use crate::state::{LibraryState, Moment, SectionView, SetSong, SetView, TagColours};
use crate::ui::set_size::Measures;
use crate::ui::shape::{IntensityShape, Pick, Progress};
use crate::ui::times_beside_line::times_beside_line;

pub struct SetPicture<'a> {
    pub view: &'a SetView,
    pub selected: Option<TrackId>,
    pub colours: &'a TagColours,
    pub state: Entity<LibraryState>,
    pub measures: Measures,
    /// The point under the pointer, if it is on the picture.
    pub pointed: Option<Moment>,
}

impl SetPicture<'_> {
    pub fn render(self) -> AnyElement {
        let whole: f64 = self.view.sections.iter().map(|s| s.width()).sum();
        if whole == 0.0 {
            return div().into_any_element();
        }
        let sections = self.view.sections.iter().filter(|s| !s.songs.is_empty());
        let songs = h_flex()
            .w_full()
            .items_end()
            .gap(px(4.))
            .children(sections.map(|section| {
                let share = (section.width() / whole) as f32;
                let bars = h_flex().w_full().items_start().gap(px(1.)).children(
                    section
                        .songs
                        .iter()
                        .map(|song| self.bar(song, (song.width() / section.width()) as f32)),
                );
                v_flex()
                    .w(relative(share))
                    .min_w_0()
                    .child(bars)
                    .child(self.tag_runs(section))
                    .child(
                        h_flex()
                            .mt(px(6.))
                            .pr(px(8.))
                            .gap(px(6.))
                            .text_size(px(look::size::SMALL))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(section.name.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(section.minutes()),
                            ),
                    )
            }));
        div()
            .relative()
            .w_full()
            .child(songs)
            .children(
                self.pointed
                    .as_ref()
                    .map(|moment| times_beside_line(moment, self.measures.picture_height)),
            )
            .into_any_element()
    }

    fn bar(&self, song: &SetSong, share: f32) -> AnyElement {
        let (id, state) = (song.id, self.state.clone());
        let on_pick: Pick = Rc::new(move |fraction, _, cx| {
            state.update(cx, |state, cx| {
                state.select_set_song(id);
                state.play(id, fraction, state.set_order());
                cx.notify();
            })
        });
        let selected = self.selected == Some(id);
        let shape = IntensityShape {
            intensity: song.row.as_ref().and_then(|row| row.intensity),
            played: None,
            progress: Progress::Playhead,
            height: self.measures.picture_height,
            on_pick: Some(on_pick),
        };
        let state = self.state.clone();
        let on_point: Pick = Rc::new(move |fraction, _, cx| {
            state.update(cx, |state, cx| {
                state.point_at_set(Some((id, fraction)));
                cx.notify();
            })
        });
        v_flex()
            .w(relative(share))
            .min_w_0()
            .child(
                div()
                    .h(px(self.measures.picture_height))
                    .w_full()
                    .child(shape.render_unlabelled(
                        SharedString::from(format!("bar-{}", id.0)),
                        Some(on_point),
                    )),
            )
            .when(selected, |bar| {
                bar.child(div().h(px(2.)).w_full().bg(rgb(TEXT)))
            })
            .into_any_element()
    }

    /// A line in each tag's colour under the songs that carry it.
    fn tag_runs(&self, section: &SectionView) -> impl IntoElement {
        let whole = section.width();
        h_flex()
            .w_full()
            .mt(px(3.))
            .gap(px(1.))
            .children(section.tag_runs().into_iter().map(|run| {
                let colour = run
                    .tag
                    .as_deref()
                    .map_or(OUTLINE, |tag| self.colours.of(tag));
                v_flex()
                    .w(relative((run.width / whole) as f32))
                    .min_w_0()
                    .child(div().h(px(self.measures.tag_line)).w_full().bg(rgb(colour)))
            }))
    }
}
