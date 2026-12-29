//! The columns of a song row, and which of them a list has room for.

use crate::track_column::TrackColumn;

pub const GAP: f32 = 14.0;
const NARROWEST_SONG: f32 = 150.0;

/// What sits side by side in a row. Title and artist share a place, and
/// each can still be sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Play,
    Song,
    Feel,
    Shape,
    Tempo,
    Key,
    Length,
}

impl Place {
    const ALL: [Place; 7] = [
        Self::Play,
        Self::Song,
        Self::Feel,
        Self::Shape,
        Self::Tempo,
        Self::Key,
        Self::Length,
    ];

    pub fn sorts_by(self) -> &'static [TrackColumn] {
        match self {
            Self::Play => &[],
            Self::Song => &[TrackColumn::Title, TrackColumn::Artist],
            Self::Feel => &[TrackColumn::Tags],
            Self::Shape => &[TrackColumn::Shape],
            Self::Tempo => &[TrackColumn::Tempo],
            Self::Key => &[TrackColumn::Key],
            Self::Length => &[TrackColumn::Length],
        }
    }

    pub fn name(self) -> String {
        self.sorts_by()
            .iter()
            .map(|column| column.name())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The least the place needs; only the song takes more.
    fn least_width(self) -> f32 {
        match self {
            Self::Play => 40.0 + GAP,
            Self::Song => NARROWEST_SONG,
            Self::Feel => 160.0 + GAP,
            Self::Shape => 70.0 + GAP,
            Self::Tempo => 48.0 + GAP,
            Self::Key => 64.0 + GAP,
            Self::Length => 72.0 + GAP,
        }
    }
}

/// Which list the columns are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListKind {
    /// The Library, or the songs of a tag.
    Songs,
    /// Feel holds buttons for each song, its answers or a sound tag's switch,
    /// which always stay.
    WithButtons,
}

impl ListKind {
    /// What a narrow list leaves out, first to go first.
    fn leaves_out(self) -> [Place; 4] {
        match self {
            Self::Songs => [Place::Tempo, Place::Key, Place::Feel, Place::Shape],
            Self::WithButtons => [Place::Tempo, Place::Key, Place::Shape, Place::Length],
        }
    }
}

/// The places a list shows, and how wide each is.
#[derive(Debug, Clone, PartialEq)]
pub struct Columns {
    places: Vec<Place>,
    list_width: f32,
}

impl Columns {
    /// The places that fit in `list_width`.
    pub fn fitting(list_width: f32, kind: ListKind) -> Self {
        let mut places = Place::ALL.to_vec();
        for place in kind.leaves_out() {
            if least_width_of(&places) <= list_width {
                break;
            }
            places.retain(|&kept| kept != place);
        }
        Self { places, list_width }
    }

    pub fn places(&self) -> &[Place] {
        &self.places
    }

    pub fn has(&self, place: Place) -> bool {
        self.places.contains(&place)
    }

    /// The song takes whatever room the others leave.
    pub fn width_of(&self, place: Place) -> f32 {
        if place != Place::Song {
            return place.least_width();
        }
        let others = least_width_of(&self.places) - NARROWEST_SONG;
        (self.list_width - others).max(0.0)
    }
}

fn least_width_of(places: &[Place]) -> f32 {
    places.iter().map(|place| place.least_width()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_column_shows_at_688_points() {
        assert_eq!(
            Columns::fitting(688.0, ListKind::Songs).places(),
            Place::ALL
        );
    }

    #[test]
    fn only_bpm_is_left_out_at_635_points() {
        assert_eq!(
            Columns::fitting(635.0, ListKind::Songs).places(),
            [
                Place::Play,
                Place::Song,
                Place::Feel,
                Place::Shape,
                Place::Key,
                Place::Length
            ]
        );
    }

    #[test]
    fn length_stays_at_364_points() {
        assert_eq!(
            Columns::fitting(364.0, ListKind::Songs).places(),
            [Place::Play, Place::Song, Place::Length]
        );
    }

    #[test]
    fn answers_stay_at_364_points_and_length_goes() {
        assert_eq!(
            Columns::fitting(364.0, ListKind::WithButtons).places(),
            [Place::Play, Place::Song, Place::Feel]
        );
    }

    #[test]
    fn the_song_takes_the_room_that_is_left() {
        let columns = Columns::fitting(364.0, ListKind::Songs);

        assert_eq!(columns.width_of(Place::Song), 224.0);
    }

    #[test]
    fn the_song_gives_way_to_the_answers() {
        let columns = Columns::fitting(364.0, ListKind::WithButtons);

        assert_eq!(columns.width_of(Place::Song), 136.0);
    }
}
