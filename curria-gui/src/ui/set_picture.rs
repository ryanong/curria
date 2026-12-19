//! The whole journey as one picture: each song as wide as it is long, drawn
//! by its intensity, with its tag's colour beneath.

use std::rc::Rc;

use curria::catalog::TrackId;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, div,
    prelude::FluentBuilder as _, px, relative, rgb,
};

use crate::look::{self, OUTLINE, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::{JourneySong, JourneyView, LibraryState, SectionView, TagColours};
use crate::ui::journey_size::Measures;
use crate::ui::shape::{IntensityShape, Pick, Progress};

pub struct JourneyPicture<'a> {
    pub view: &'a JourneyView,
    pub selected: Option<TrackId>,
    pub colours: &'a TagColours,
    pub state: Entity<LibraryState>,
    pub measures: Measures,
}

impl JourneyPicture<'_> {
    pub fn render(self) -> AnyElement {
        let whole: f64 = self.view.sections.iter().map(|s| s.width()).sum();
        if whole == 0.0 {
            return div().into_any_element();
        }
        let expanded = self.measures.expanded;
        let sections = self.view.sections.iter().filter(|s| !s.songs.is_empty());
        h_flex()
            .w_full()
            .items_end()
            .gap(px(if expanded { 12. } else { 4. }))
            .children(sections.map(|section| {
                let share = (section.width() / whole) as f32;
                let bars = h_flex()
                    .w_full()
                    .items_start()
                    .gap(px(if expanded { 3. } else { 1. }))
                    .children(
                        section
                            .songs
                            .iter()
                            .map(|song| self.bar(song, (song.width() / section.width()) as f32)),
                    );
                v_flex()
                    .w(relative(share))
                    .min_w_0()
                    .when(expanded, |part| part.child(section_title(section)))
                    .child(bars)
                    .child(self.tag_runs(section))
            }))
            .into_any_element()
    }

    fn bar(&self, song: &JourneySong, share: f32) -> AnyElement {
        let (id, state) = (song.id, self.state.clone());
        let on_pick: Pick = Rc::new(move |fraction, _, cx| {
            state.update(cx, |state, cx| {
                state.select_journey_song(id);
                state.play(id, fraction);
                cx.notify();
            })
        });
        let selected = self.selected == Some(id);
        let shape = IntensityShape {
            intensity: song.row.as_ref().and_then(|row| row.intensity),
            played: None,
            progress: Progress::Playhead,
            height: self.measures.picture_height,
            on_pick,
        };
        v_flex()
            .w(relative(share))
            .min_w_0()
            .child(
                div()
                    .h(px(self.measures.picture_height))
                    .w_full()
                    .child(shape.render(SharedString::from(format!("bar-{}", id.0)))),
            )
            .when(selected, |bar| {
                bar.child(div().h(px(2.)).w_full().bg(rgb(TEXT)))
            })
            .into_any_element()
    }

    /// A line in each tag's colour under the songs that carry it, named
    /// beneath when expanded.
    fn tag_runs(&self, section: &SectionView) -> impl IntoElement {
        let whole = section.width();
        let gap = if self.measures.expanded { 3. } else { 1. };
        h_flex()
            .w_full()
            .mt(px(3.))
            .gap(px(gap))
            .children(section.tag_runs().into_iter().map(|run| {
                let colour = run
                    .tag
                    .as_deref()
                    .map_or(OUTLINE, |tag| self.colours.of(tag));
                v_flex()
                    .w(relative((run.width / whole) as f32))
                    .min_w_0()
                    .child(div().h(px(self.measures.tag_line)).w_full().bg(rgb(colour)))
                    .when(self.measures.expanded, |run_view| {
                        run_view.child(tag_name(run.tag.unwrap_or_default()))
                    })
            }))
    }
}

/// The section's name and length, above its songs when expanded.
fn section_title(section: &SectionView) -> impl IntoElement {
    v_flex()
        .mb(px(8.))
        .child(
            div()
                .truncate()
                .font_family(look::font::DISPLAY)
                .text_size(px(look::size::SECTION))
                .font_weight(gpui_kit::FontWeight::BOLD)
                .child(section.name.clone()),
        )
        .child(div().text_color(rgb(TEXT_MUTED)).child(section.minutes()))
}

/// A run's tag, under its line when expanded.
fn tag_name(tag: String) -> impl IntoElement {
    div()
        .pt(px(4.))
        .truncate()
        .text_size(px(look::size::CAPTION))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_SOFT))
        .child(tag)
}
