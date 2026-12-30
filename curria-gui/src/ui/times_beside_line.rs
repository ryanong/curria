//! The time played and the time left, either side of the line under the
//! pointer on a set's picture.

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

/// Laid over the top `height` of the picture, without taking its clicks.
pub fn times_beside_line(moment: &Moment, height: f32) -> impl IntoElement + use<> {
    let (played, left) = (moment.played_words(), moment.left_words());
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, cx| {
            if hitbox.is_hovered(window) {
                paint_times(&hitbox, played, left, window, cx);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .w_full()
    .h(px(height))
}

fn paint_times(hitbox: &Hitbox, played: String, left: String, window: &mut Window, cx: &mut App) {
    let (played, left) = (shaped(played, window), shaped(left, window));
    let picture = hitbox.bounds;
    let pointer = f32::from(window.mouse_position().x - picture.left());
    let (played_at, left_at) = places(
        pointer,
        backing_width(&played),
        backing_width(&left),
        f32::from(picture.size.width),
    );
    for (time, at) in [(played, played_at), (left, left_at)] {
        paint_time(&time, picture.origin + point(px(at), px(0.0)), window, cx);
    }
}

/// Where the two times start: either side of the pointer, or as near to it as
/// keeps both within the picture.
fn places(pointer: f32, played: f32, left: f32, picture: f32) -> (f32, f32) {
    let between = 2.0 * BESIDE_LINE;
    let furthest = (picture - played - between - left).max(0.0);
    let played_at = (pointer - BESIDE_LINE - played).clamp(0.0, furthest);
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
    fn the_times_are_either_side_of_the_pointer() {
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
