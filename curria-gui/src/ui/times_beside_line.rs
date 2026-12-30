//! The time played and the time left, either side of a line on a set's
//! picture: the line under the pointer, or else the line where the set is
//! playing.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    App, Bounds, Hitbox, HitboxBehavior, Hsla, IntoElement, Pixels, Point, ShapedLine,
    SharedString, Styled as _, TextAlign, Window, canvas, fill, point, px, rgb, size,
};

use crate::look::{self, BACKGROUND, TEXT};
use crate::state::Moment;

const BESIDE_LINE: f32 = 4.0;
const PADDING: f32 = 5.0;
const HEIGHT: f32 = 18.0;
const BACKING_OPACITY: f32 = 0.8;

/// Where the line of the playing song was painted across the window, once it
/// has been.
pub type PlayingLine = Rc<Cell<Option<Pixels>>>;

pub struct TimesBesideLine {
    /// The point under the pointer, if it is on the picture.
    pub pointed: Option<Moment>,
    /// The point the set is playing, if its song is loaded.
    pub playing: Option<Moment>,
    pub playing_line: PlayingLine,
}

impl TimesBesideLine {
    /// Laid over the top `height` of the picture, without taking its clicks.
    pub fn render(self, height: f32) -> impl IntoElement {
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, cx| {
                if let Some((moment, line)) = self.shown(&hitbox, window) {
                    paint_times(moment, line, hitbox.bounds, window, cx);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(px(height))
    }

    /// The moment to show the times of, and where its line is.
    fn shown(&self, hitbox: &Hitbox, window: &Window) -> Option<(&Moment, Pixels)> {
        let pointed = self.pointed.as_ref().filter(|_| hitbox.is_hovered(window));
        match pointed {
            Some(moment) => Some((moment, window.mouse_position().x)),
            None => self.playing.as_ref().zip(self.playing_line.get()),
        }
    }
}

fn paint_times(
    moment: &Moment,
    line: Pixels,
    picture: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let played = shaped(moment.played_words(), window);
    let left = shaped(moment.left_words(), window);
    let (played_at, left_at) = places(
        f32::from(line - picture.left()),
        backing_width(&played),
        backing_width(&left),
        f32::from(picture.size.width),
    );
    for (time, at) in [(played, played_at), (left, left_at)] {
        paint_time(&time, picture.origin + point(px(at), px(0.0)), window, cx);
    }
}

/// Where the two times start: either side of the line, or as near to it as
/// keeps both within the picture.
fn places(line: f32, played: f32, left: f32, picture: f32) -> (f32, f32) {
    let between = 2.0 * BESIDE_LINE;
    let furthest = (picture - played - between - left).max(0.0);
    let played_at = (line - BESIDE_LINE - played).clamp(0.0, furthest);
    (played_at, played_at + played + between)
}

fn shaped(words: String, window: &Window) -> ShapedLine {
    let mut run = window.text_style().to_run(words.len());
    run.color = Hsla::from(rgb(TEXT));
    let words = SharedString::from(words);
    window
        .text_system()
        .shape_line(words, px(look::size::CAPTION), &[run], None)
}

fn backing_width(time: &ShapedLine) -> f32 {
    f32::from(time.width) + 2.0 * PADDING
}

fn paint_time(time: &ShapedLine, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let backing = Bounds::new(origin, size(px(backing_width(time)), px(HEIGHT)));
    let colour = Hsla::from(rgb(BACKGROUND)).opacity(BACKING_OPACITY);
    window.paint_quad(fill(backing, colour).corner_radii(px(4.0)));
    let words_at = origin + point(px(PADDING), px(0.0));
    time.paint(words_at, px(HEIGHT), TextAlign::Left, None, window, cx)
        .expect("failed to paint a time");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_times_are_either_side_of_the_line() {
        assert_eq!(places(200.0, 40.0, 50.0, 400.0), (156.0, 204.0));
    }

    #[test]
    fn both_times_stay_on_the_picture_at_its_start() {
        assert_eq!(places(0.0, 40.0, 50.0, 400.0), (0.0, 48.0));
    }

    #[test]
    fn both_times_stay_on_the_picture_at_its_end() {
        assert_eq!(places(400.0, 40.0, 50.0, 400.0), (302.0, 350.0));
    }
}
