//! Songs and sets found by name, folded once as they load, and the rows a
//! search lists for them.

use curria::catalog::TrackId;
use curria::sets::{Direction, Set, SetEntry};
use curria::{FoldedName, ListedTrack, NameHit, NameSubject};

use super::track_list::TrackList;

/// Every song's and set's name, folded for matching.
#[derive(Default)]
pub struct NameIndex {
    songs: Vec<FoldedName>,
    sets: Vec<FoldedName>,
    all: Vec<FoldedName>,
}

impl NameIndex {
    pub fn fold_songs(&mut self, tracks: &[ListedTrack]) {
        self.songs = tracks
            .iter()
            .map(|listed| {
                let track = &listed.track;
                let artist = track.tags.artist.as_deref().unwrap_or_default();
                FoldedName::song(track.id(), track.display_title(), artist)
            })
            .collect();
        self.join();
    }

    pub fn fold_sets(&mut self, entries: &[SetEntry]) {
        self.sets = entries
            .iter()
            .map(|entry| FoldedName::set(entry.id, &entry.name))
            .collect();
        self.join();
    }

    pub fn all(&self) -> &[FoldedName] {
        &self.all
    }

    fn join(&mut self) {
        self.all = self.sets.iter().chain(&self.songs).cloned().collect();
    }
}

/// One name match as the list shows it.
#[derive(Debug, Clone)]
pub enum NameRow {
    Set(SetEntry),
    Song(Box<NamedSong>),
}

/// A song found by name and, beside a set, how it fits there.
#[derive(Debug, Clone)]
pub struct NamedSong {
    pub listed: ListedTrack,
    /// How well it follows the set's selected song, once ranked.
    pub fit: Option<u8>,
    /// Which way it goes from the set's selected song.
    pub direction: Option<Direction>,
    /// Counted from 1 through the whole set, when it is in the open set.
    pub song_in_set: Option<usize>,
}

/// `1:12:40`, or `42:10` for less than an hour.
pub fn set_length_words(entry: &SetEntry) -> String {
    let whole = entry.length_secs.round() as u64;
    let (hours, minutes, seconds) = (whole / 3600, whole / 60 % 60, whole % 60);
    match hours {
        0 => format!("{minutes}:{seconds:02}"),
        _ => format!("{hours}:{minutes:02}:{seconds:02}"),
    }
}

/// `in set · song 3`, `calmer`, `72%`: how a name match sits beside a set.
pub fn fit_words(song: &NamedSong) -> Vec<String> {
    let place = song
        .song_in_set
        .map(|place| format!("in set · song {place}"));
    let direction = song
        .direction
        .map(|direction| direction.name().to_lowercase());
    let fit = song.fit.map(|fit| format!("{fit}%"));
    [place, direction, fit].into_iter().flatten().collect()
}

/// What name rows are built against beside a set.
pub struct BesideSet<'a> {
    pub set: &'a Set,
    pub compared: Option<&'a ListedTrack>,
    pub fit: &'a dyn Fn(TrackId) -> Option<u8>,
}

/// Rows for `hits`, within the filters. No set is by an artist or on an album,
/// so a narrowed Library lists none. Beside a set, sets are left out too and
/// songs carry how they fit, but nothing is left out for fitting badly.
pub fn name_rows(
    hits: &[NameHit],
    tracks: &TrackList,
    entries: &[SetEntry],
    beside: Option<&BesideSet>,
) -> Vec<NameRow> {
    hits.iter()
        .filter_map(|hit| match hit.subject {
            NameSubject::Set(id) if beside.is_none() && !tracks.is_narrowed() => entries
                .iter()
                .find(|entry| entry.id == id)
                .cloned()
                .map(NameRow::Set),
            NameSubject::Set(_) => None,
            NameSubject::Song(id) => {
                let listed = tracks.find(id).filter(|listed| tracks.keeps(listed))?;
                Some(NameRow::Song(Box::new(named_song(listed, beside))))
            }
        })
        .collect()
}

fn named_song(listed: &ListedTrack, beside: Option<&BesideSet>) -> NamedSong {
    let id = listed.track.id();
    NamedSong {
        listed: listed.clone(),
        fit: beside.and_then(|beside| (beside.fit)(id)),
        direction: beside
            .and_then(|beside| beside.compared)
            .filter(|compared| compared.track.id() != id)
            .and_then(|compared| direction_between(compared, listed)),
        song_in_set: beside.and_then(|beside| place_in(beside.set, id)),
    }
}

fn direction_between(from: &ListedTrack, to: &ListedTrack) -> Option<Direction> {
    let (from, to) = (from.intensity?.overall(), to.intensity?.overall());
    Direction::ALL
        .into_iter()
        .find(|direction| direction.fits(from, to))
}

fn place_in(set: &Set, song: TrackId) -> Option<usize> {
    set.songs().position(|id| id == song).map(|index| index + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::listed;
    use crate::workers::RequestId;
    use curria::sets::{Place, SetId};

    fn entry(id: i64, name: &str) -> SetEntry {
        SetEntry {
            id: SetId(id),
            name: name.into(),
            folder: None,
            song_count: 0,
            length_secs: 0.0,
            songs: Vec::new(),
        }
    }

    fn tracks(listed: Vec<ListedTrack>) -> TrackList {
        let mut tracks = TrackList::default();
        tracks.awaiting(RequestId(1));
        tracks.receive(RequestId(1), listed);
        tracks
    }

    #[test]
    fn a_set_over_an_hour_gives_its_length_in_hours() {
        let sunday = SetEntry {
            length_secs: 4360.0,
            ..entry(7, "Sunday Wave")
        };

        assert_eq!(set_length_words(&sunday), "1:12:40");
    }

    #[test]
    fn beside_a_set_sets_are_not_listed() {
        let hits = [NameHit {
            subject: NameSubject::Set(SetId(7)),
            typos: 0,
        }];
        let set = Set::new(SetId(1), "Friday");
        let beside = BesideSet {
            set: &set,
            compared: None,
            fit: &|_| None,
        };

        let rows = name_rows(
            &hits,
            &tracks(Vec::new()),
            &[entry(7, "Sunday Wave")],
            Some(&beside),
        );

        assert!(rows.is_empty());
    }

    #[test]
    fn a_song_already_in_the_set_is_marked_with_its_place() {
        let hits = [NameHit {
            subject: NameSubject::Song(TrackId(3)),
            typos: 0,
        }];
        let mut set = Set::new(SetId(1), "Friday");
        set.place(TrackId(1), Place::new(0, 0)).unwrap();
        set.place(TrackId(2), Place::new(1, 0)).unwrap();
        set.place(TrackId(3), Place::new(1, 1)).unwrap();
        let beside = BesideSet {
            set: &set,
            compared: None,
            fit: &|_| None,
        };
        let tracks = tracks((1..=3).map(|id| listed(id, &[])).collect());

        let rows = name_rows(&hits, &tracks, &[], Some(&beside));

        let [NameRow::Song(song)] = rows.as_slice() else {
            panic!("one song expected, got {rows:?}");
        };
        assert_eq!(song.song_in_set, Some(3));
    }
}
