//! Above the Library narrowed to an artist or album: a chip that names it,
//! and a line on how its songs are used in sets and tagged.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, font, px, rgb,
};

use crate::look::{self, RAISED, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::{Area, ArtistSummary, LibraryState, RowTag, SetUse};
use crate::ui::controls::plain_button;
use crate::ui::fitting::{count_that_fit, width_of};
use crate::ui::tag_chip::tag_pill;
use crate::ui::words::headline;

const CHIP_HEIGHT: f32 = 32.0;
/// Between the words of the line.
const GAP: f32 = 5.0;

pub struct NarrowedHeading {
    state: Entity<LibraryState>,
    width: f32,
}

impl NarrowedHeading {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state, width: 0.0 }
    }

    pub fn fit_to(&mut self, width: f32, cx: &mut Context<Self>) {
        if width != self.width {
            self.width = width;
            cx.notify();
        }
    }

    /// `[Harold Budd ×]`.
    fn render_chip(&self, name: String, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let clear = plain_button("stop-narrowing", "×", TEXT_SOFT, cx)
            .h(px(CHIP_HEIGHT))
            .accessibility_label("Show the whole library")
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.update(cx, |state, cx| {
                    state.stop_narrowing();
                    cx.notify();
                })
            }));
        h_flex()
            .min_w_0()
            .h(px(CHIP_HEIGHT))
            .pl(px(14.))
            .rounded(px(CHIP_HEIGHT / 2.))
            .bg(rgb(RAISED))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().min_w_0().truncate().child(name))
            .child(div().flex_none().child(clear))
    }

    /// `4 songs, 2 used in sets: Sunday Wave (2), Friday (1)`, with as many
    /// sets as fit.
    fn render_sets(&self, summary: &ArtistSummary, window: &Window) -> AnyElement {
        let opening = summary.opening_words();
        let words = with_commas(&summary.sets);
        let measure =
            |words: &str| width_of(words, &font(look::font::BODY), look::size::SMALL, window) + GAP;
        let widths: Vec<f32> = words.iter().map(|words| measure(words)).collect();
        let room = self.width - measure(&opening);
        let listed = count_that_fit(&widths, room, measure(&more_words(words.len())));
        let left_out = words.len() - listed.min(words.len());
        let sets = summary.sets.iter().zip(words).take(listed);
        h_flex()
            .min_w_0()
            .max_w_full()
            .gap(px(GAP))
            .child(div().flex_none().child(opening))
            .children(sets.map(|(set, words)| self.set_link(set, words)))
            .children((left_out > 0).then(|| div().flex_none().child(more_words(left_out))))
            .into_any_element()
    }

    fn set_link(&self, set: &SetUse, words: String) -> impl IntoElement + use<> {
        div()
            .id(("narrowed-set", set.id.0 as u64))
            .test_support()
            .min_w_0()
            .truncate()
            .cursor_pointer()
            .text_color(rgb(TEXT_SOFT))
            .hover(|style| style.text_color(rgb(TEXT)))
            .on_click(self.opens(Area::Set(set.id)))
            .child(words)
    }

    fn tag_link(&self, tag: &str, cx: &App) -> impl IntoElement + use<> {
        let colour = self.state.read(cx).tag_colours().of(tag);
        let row_tag = RowTag {
            name: tag.to_string(),
            partly: false,
        };
        div()
            .id(SharedString::from(format!("narrowed-tag-{tag}")))
            .test_support()
            .cursor_pointer()
            .on_click(self.opens(Area::PersonalTag(tag.to_string())))
            .child(tag_pill(&row_tag, colour))
    }

    fn opens(
        &self,
        area: Area,
    ) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static + use<> {
        let state = self.state.clone();
        move |_, _, cx| {
            state.update(cx, |state, cx| {
                state.open_area(area.clone());
                cx.notify();
            })
        }
    }

    /// The tags go under the sets where there is no room beside them.
    fn render_line(&self, summary: &ArtistSummary, window: &Window, cx: &App) -> AnyElement {
        let tags = summary.tags.iter().map(|tag| self.tag_link(tag, cx));
        h_flex()
            .flex_wrap()
            .gap_x(px(12.))
            .gap_y(px(6.))
            .text_size(px(look::size::SMALL))
            .text_color(rgb(TEXT_MUTED))
            .child(self.render_sets(summary, window))
            .child(h_flex().flex_none().gap(px(6.)).children(tags))
            .into_any_element()
    }
}

impl Render for NarrowedHeading {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let name = state.tracks().narrowing().map(|narrowing| narrowing.name());
        let (Some(name), Some(summary)) = (name, state.artist_summary()) else {
            return div();
        };
        let title = (!state.search().is_active())
            .then(|| headline("Library".into(), look::size::SECTION + 8.));
        v_flex()
            .flex_none()
            .mt(px(16.))
            .gap(px(10.))
            .child(
                h_flex()
                    .gap(px(12.))
                    .children(title.map(|title| div().flex_none().child(title)))
                    .child(self.render_chip(name, cx)),
            )
            .child(self.render_line(&summary, window, cx))
    }
}

/// Each set's words, with a comma where another follows.
fn with_commas(sets: &[SetUse]) -> Vec<String> {
    let last = sets.len().saturating_sub(1);
    sets.iter()
        .enumerate()
        .map(|(nth, set)| {
            if nth == last {
                set.words()
            } else {
                format!("{},", set.words())
            }
        })
        .collect()
}

fn more_words(count: usize) -> String {
    format!("+{count} more")
}
