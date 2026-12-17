use gpui_kit::base::h_flex;
use gpui_kit::{
    Context, Entity, FontWeight, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px, rgb,
};

use crate::look::{self, ACCENT, BACKGROUND, PAGE_MARGIN, SELECTED, TEXT, TEXT_MUTED};
use crate::state::{Area, LibraryState};
use crate::ui::controls::filled_button;

/// The four areas, with the open one marked, and how the library stands.
pub struct NavBar {
    state: Entity<LibraryState>,
    _state_changes: Subscription,
}

impl NavBar {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _state_changes: state_changes,
        }
    }

    fn tab(&self, area: Area, open: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (fill, ink) = if open {
            (SELECTED, TEXT)
        } else {
            (BACKGROUND, TEXT_MUTED)
        };
        filled_button(area.name(), area.name(), fill, ink, cx)
            .children(self.waiting_in(area, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state.update(cx, |state, cx| {
                    state.open_area(area);
                    cx.notify();
                });
            }))
    }

    fn waiting_in(&self, area: Area, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let waiting = self.state.read(cx).new_songs().waiting();
        (area == Area::NewSongs && waiting > 0).then(|| {
            div()
                .ml_1()
                .text_color(rgb(ACCENT))
                .child(with_thousands(waiting))
        })
    }

    fn standing(&self, cx: &Context<Self>) -> String {
        let state = self.state.read(cx);
        let songs = format!("{} songs", with_thousands(state.tracks().len()));
        std::iter::once(songs)
            .chain(state.learning().describe())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

impl Render for NavBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.state.read(cx).navigation().current();
        let tabs: Vec<_> = Area::ALL
            .into_iter()
            .map(|area| self.tab(area, area == open, cx))
            .collect();
        h_flex()
            .flex_none()
            .gap(px(20.))
            .px(px(PAGE_MARGIN))
            .py(px(16.))
            .child(
                div()
                    .mr(px(12.))
                    .font_family(look::font::DISPLAY)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(look::size::BRAND))
                    .text_color(rgb(TEXT))
                    .child("curria"),
            )
            .child(h_flex().flex_none().gap_1().children(tabs))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_right()
                    .text_color(rgb(TEXT_MUTED))
                    .child(self.standing(cx)),
            )
    }
}

fn with_thousands(count: usize) -> String {
    let digits = count.to_string();
    let groups: Vec<_> = digits
        .as_bytes()
        .rchunks(3)
        .rev()
        .map(String::from_utf8_lossy)
        .collect();
    groups.join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_counts_are_grouped_in_thousands() {
        assert_eq!(with_thousands(94), "94");
        assert_eq!(with_thousands(1011), "1,011");
        assert_eq!(with_thousands(1200345), "1,200,345");
    }
}
