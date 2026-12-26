//! How many name matches are listed above the sound results.

use crate::ui::{narrow_song_list, narrow_song_row, song_list, song_row};

/// With All chosen, at most this many names show before "+N more".
const FIRST_NAMES: usize = 5;

pub const HEADING_HEIGHT: f32 = 40.0;
pub const MORE_HEIGHT: f32 = 38.0;

/// How tall the rows under both headings are, and the header of the sounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowHeights {
    pub row: f32,
    pub header: f32,
}

impl RowHeights {
    pub const LIBRARY: Self = Self {
        row: song_row::ROW_HEIGHT,
        header: song_list::HEADER_HEIGHT,
    };
    pub const BESIDE_SET: Self = Self {
        row: narrow_song_row::ROW_HEIGHT,
        header: narrow_song_list::HEADER_HEIGHT,
    };
}

/// How many of `matches` to list where there are no sound results to leave
/// room for.
pub fn first_names(matches: usize) -> usize {
    matches.min(FIRST_NAMES)
}

/// How many of `matches` to list in `height` with the first sound result still
/// in sight: at least one, and at most as many as `first_names`.
pub fn names_above_sounds(matches: usize, height: f32, heights: RowHeights) -> usize {
    let first_sound = HEADING_HEIGHT + heights.header + heights.row;
    let room = height - HEADING_HEIGHT - first_sound;
    let rows_in = |room: f32| (room / heights.row).max(0.0) as usize;
    if matches <= FIRST_NAMES && matches <= rows_in(room) {
        return matches;
    }
    first_names(matches).min(rows_in(room - MORE_HEIGHT).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tall_window_lists_five_of_seven_names() {
        assert_eq!(names_above_sounds(7, 640.0, RowHeights::LIBRARY), 5);
    }

    #[test]
    fn a_short_window_lists_fewer_names_and_leaves_room_for_more() {
        // 40 + 3 × 60 + 38 for the names, 40 + 36 + 60 for the first sound.
        assert_eq!(names_above_sounds(7, 394.0, RowHeights::LIBRARY), 3);
        assert_eq!(names_above_sounds(7, 393.0, RowHeights::LIBRARY), 2);
    }

    #[test]
    fn names_that_all_fit_need_no_room_for_more() {
        assert_eq!(names_above_sounds(3, 356.0, RowHeights::LIBRARY), 3);
    }

    #[test]
    fn one_name_is_listed_however_short_the_window() {
        assert_eq!(names_above_sounds(7, 100.0, RowHeights::LIBRARY), 1);
    }

    #[test]
    fn no_names_are_listed_when_none_match() {
        assert_eq!(names_above_sounds(0, 100.0, RowHeights::LIBRARY), 0);
    }
}
