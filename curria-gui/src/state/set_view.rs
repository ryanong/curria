//! What the set panel draws: each section's songs with what the library
//! knows of them, and the length of the whole.

use curria::catalog::TrackId;
use curria::sets::Set;

use super::{TrackList, TrackRow};

/// How long a song of unknown length is drawn, so it can still be seen.
const UNKNOWN_LENGTH_SECS: f64 = 60.0;

pub struct SetView {
    pub sections: Vec<SectionView>,
}

pub struct SectionView {
    pub name: String,
    pub songs: Vec<SetSong>,
}

/// A point in the set: the song playing there, and the time either side.
#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    pub title: String,
    pub artist: String,
    pub played_secs: f64,
    pub left_secs: f64,
}

impl Moment {
    /// "Odo · Artist".
    pub fn song_words(&self) -> String {
        format!("{} · {}", self.title, self.artist)
    }

    /// "35 min".
    pub fn played_words(&self) -> String {
        minutes_words(self.played_secs)
    }

    /// "35 min".
    pub fn left_words(&self) -> String {
        minutes_words(self.left_secs)
    }
}

fn minutes_words(secs: f64) -> String {
    format!("{} min", (secs / 60.0).round() as u64)
}

pub struct SetSong {
    pub id: TrackId,
    /// `None` when the library no longer has the song.
    pub row: Option<TrackRow>,
    /// What the catalogue calls the song, for one the library lacks.
    pub name: Option<SongName>,
}

/// A song's title and artist as the catalogue last knew them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongName {
    pub id: TrackId,
    pub title: String,
    pub artist: String,
}

impl SongName {
    pub fn of(track: &curria::catalog::Track) -> Self {
        Self {
            id: track.id(),
            title: track.display_title().to_string(),
            artist: track.tags.artist.clone().unwrap_or_default(),
        }
    }
}

/// Songs side by side with the same tag, or none.
#[derive(Debug, Clone, PartialEq)]
pub struct TagRun {
    pub tag: Option<String>,
    pub width: f64,
}

impl SetSong {
    pub fn tag(&self) -> Option<String> {
        Some(self.row.as_ref()?.tags.first()?.name.clone())
    }

    /// How wide the song is in the picture: as wide as it is long.
    pub fn width(&self) -> f64 {
        self.row
            .as_ref()
            .and_then(|row| row.duration_secs)
            .unwrap_or(UNKNOWN_LENGTH_SECS)
    }

    pub fn artist(&self) -> String {
        self.row
            .as_ref()
            .map(|row| row.artist.clone())
            .unwrap_or_default()
    }

    pub fn title(&self) -> String {
        match (&self.row, &self.name) {
            (Some(row), _) => row.title.clone(),
            (None, Some(name)) => name.title.clone(),
            (None, None) => "Missing song".to_string(),
        }
    }

    pub fn is_hidden(&self) -> bool {
        self.row.as_ref().is_some_and(|row| row.is_hidden)
    }

    /// The artist, after a mark on a hidden song, or that the library no
    /// longer has the song.
    pub fn artist_line(&self) -> String {
        match (&self.row, &self.name) {
            (Some(row), _) if !row.is_hidden => row.artist.clone(),
            (Some(row), _) if row.artist.is_empty() => "Hidden".to_string(),
            (Some(row), _) => format!("Hidden · {}", row.artist),
            (None, Some(name)) if !name.artist.is_empty() => {
                format!("{} · not in the library", name.artist)
            }
            _ => "Not in the library".to_string(),
        }
    }
}

impl SectionView {
    pub fn width(&self) -> f64 {
        self.songs.iter().map(SetSong::width).sum()
    }

    /// The section's songs in runs that share their first tag, with how
    /// wide each run is in the picture.
    pub fn tag_runs(&self) -> Vec<TagRun> {
        let mut runs: Vec<TagRun> = Vec::new();
        for song in &self.songs {
            let tag = song.tag();
            match runs.last_mut() {
                Some(run) if run.tag == tag => run.width += song.width(),
                _ => runs.push(TagRun {
                    tag,
                    width: song.width(),
                }),
            }
        }
        runs
    }

    /// "4 songs · 20 min".
    pub fn count_and_minutes(&self) -> String {
        let count = match self.songs.len() {
            1 => "1 song".to_string(),
            n => format!("{n} songs"),
        };
        format!("{count} · {}", self.minutes())
    }

    /// "20 min", from the songs whose length is known.
    pub fn minutes(&self) -> String {
        let secs: f64 = self
            .songs
            .iter()
            .filter_map(|song| song.row.as_ref()?.duration_secs)
            .sum();
        minutes_words(secs)
    }
}

impl SetView {
    pub fn of(set: &Set, tracks: &TrackList) -> Self {
        let sections = set
            .sections()
            .iter()
            .map(|section| SectionView {
                name: section.name.clone(),
                songs: section
                    .songs
                    .iter()
                    .map(|&id| SetSong {
                        id,
                        row: tracks.find(id).map(TrackRow::of),
                        name: None,
                    })
                    .collect(),
            })
            .collect();
        Self { sections }
    }

    /// Give each song the library lacks the catalogue's name for it.
    pub fn named(mut self, names: &[SongName]) -> Self {
        for song in self.sections.iter_mut().flat_map(|s| &mut s.songs) {
            if song.row.is_none() {
                song.name = names.iter().find(|name| name.id == song.id).cloned();
            }
        }
        self
    }

    /// Where `fraction` of the way through `song` falls in the whole set.
    pub fn moment(&self, song: TrackId, fraction: f64) -> Option<Moment> {
        let songs: Vec<&SetSong> = self.sections.iter().flat_map(|s| &s.songs).collect();
        let place = songs.iter().position(|each| each.id == song)?;
        let before: f64 = songs[..place].iter().map(|each| each.width()).sum();
        let whole: f64 = songs.iter().map(|each| each.width()).sum();
        let played_secs = before + songs[place].width() * fraction.clamp(0.0, 1.0);
        let row = songs[place].row.as_ref();
        Some(Moment {
            title: row.map_or_else(String::new, |row| row.title.clone()),
            artist: row.map_or_else(String::new, |row| row.artist.clone()),
            played_secs,
            left_secs: whole - played_secs,
        })
    }

    /// "14 songs · 1h 2m · 3 sections".
    pub fn totals(&self) -> String {
        let songs: Vec<_> = self.sections.iter().flat_map(|s| &s.songs).collect();
        let secs: f64 = songs
            .iter()
            .filter_map(|song| song.row.as_ref()?.duration_secs)
            .sum();
        let minutes = (secs / 60.0).round() as u64;
        let count = match songs.len() {
            1 => "1 song".to_string(),
            n => format!("{n} songs"),
        };
        let sections = match self.sections.len() {
            1 => "1 section".to_string(),
            n => format!("{n} sections"),
        };
        format!("{count} · {}h {}m · {sections}", minutes / 60, minutes % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::{listed, with_fit};
    use crate::workers::RequestId;
    use curria::sets::{Place, SetId};

    fn tracks_lasting(lengths: &[(i64, f64)]) -> TrackList {
        let tracks = lengths
            .iter()
            .map(|&(id, secs)| {
                let mut track = listed(id, &[]);
                track.track.source.duration_secs = Some(secs);
                track
            })
            .collect();
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.receive(RequestId(1), tracks);
        list
    }

    fn set_of(songs: &[i64]) -> Set {
        let mut set = Set::new(SetId(1), "Friday");
        for (index, &song) in songs.iter().enumerate() {
            set.place(TrackId(song), Place::new(0, index)).unwrap();
        }
        set
    }

    #[test]
    fn the_middle_of_a_seventy_minute_set_has_35_minutes_played_and_35_left() {
        let tracks = tracks_lasting(&[(1, 2100.0), (2, 2100.0)]);
        let view = SetView::of(&set_of(&[1, 2]), &tracks);

        let moment = view.moment(TrackId(2), 0.0).unwrap();

        assert_eq!(moment.played_words(), "35 min");
        assert_eq!(moment.left_words(), "35 min");
    }

    #[test]
    fn a_six_minute_song_is_twice_as_wide_as_a_three_minute_one() {
        let tracks = tracks_lasting(&[(1, 180.0), (2, 360.0)]);

        let view = SetView::of(&set_of(&[1, 2]), &tracks);

        let songs = &view.sections[0].songs;
        assert_eq!(songs[1].width(), 2.0 * songs[0].width());
    }

    #[test]
    fn neighbouring_songs_with_one_tag_make_one_run() {
        let mut tracks = vec![
            with_fit(listed(1, &[]), "FLOWING", 5),
            with_fit(listed(2, &[]), "FLOWING", 5),
            with_fit(listed(3, &[]), "STILL", 5),
        ];
        for track in &mut tracks {
            track.track.source.duration_secs = Some(100.0);
        }
        let mut list = TrackList::default();
        list.awaiting(RequestId(1));
        list.receive(RequestId(1), tracks);

        let view = SetView::of(&set_of(&[1, 2, 3]), &list);

        let runs = view.sections[0].tag_runs();
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].width, 200.0);
    }

    #[test]
    fn the_totals_count_songs_and_their_length() {
        let tracks = tracks_lasting(&[(1, 1800.0), (2, 1920.0)]);

        let view = SetView::of(&set_of(&[1, 2]), &tracks);

        assert_eq!(view.totals(), "2 songs · 1h 2m · 3 sections");
    }

    #[test]
    fn a_song_the_library_no_longer_has_keeps_its_catalogue_title() {
        let name = SongName {
            id: TrackId(7),
            title: "Ke Ahi".into(),
            artist: "Kora".into(),
        };

        let view = SetView::of(&set_of(&[7]), &TrackList::default()).named(&[name]);

        assert_eq!(view.sections[0].songs[0].title(), "Ke Ahi");
    }

    #[test]
    fn a_song_the_library_no_longer_has_is_shown_as_missing() {
        let view = SetView::of(&set_of(&[7]), &TrackList::default());

        assert_eq!(view.sections[0].songs[0].title(), "Missing song");
    }
}
