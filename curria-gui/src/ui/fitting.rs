//! How many words fit on a line before "+N more".

use gpui_kit::{Font, SharedString, TextRun, Window, black, px};

/// How wide `words` are on one line.
pub fn width_of(words: &str, font: &Font, size: f32, window: &Window) -> f32 {
    let run = TextRun {
        len: words.len(),
        font: font.clone(),
        color: black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let words = SharedString::from(words.replace('\n', " "));
    let line = window
        .text_system()
        .shape_line(words, px(size), &[run], None);
    f32::from(line.width)
}

/// How many of `widths` to list in `room`, leaving `more` for "+N more" when
/// some are left out. The first is always listed, cut short if it must be.
pub fn count_that_fit(widths: &[f32], room: f32, more: f32) -> usize {
    if widths.iter().sum::<f32>() <= room {
        return widths.len();
    }
    let mut used = more;
    let fitting = widths.iter().take_while(|&&width| {
        used += width;
        used <= room
    });
    fitting.count().max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_that_fit_need_no_room_for_more() {
        assert_eq!(count_that_fit(&[100.0, 100.0], 200.0, 50.0), 2);
    }

    #[test]
    fn those_left_out_leave_room_to_say_so() {
        assert_eq!(count_that_fit(&[100.0, 100.0, 100.0], 249.0, 50.0), 1);
        assert_eq!(count_that_fit(&[100.0, 100.0, 100.0], 250.0, 50.0), 2);
    }

    #[test]
    fn the_first_is_listed_however_long_it_is() {
        assert_eq!(count_that_fit(&[300.0, 20.0], 200.0, 50.0), 1);
    }
}
