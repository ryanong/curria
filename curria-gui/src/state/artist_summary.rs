//! What the library says about an artist or album: how many songs, the sets
//! they are used in, and the tags they mostly have.

use std::collections::{HashMap, HashSet};

use curria::ListedTrack;
use curria::catalog::TrackId;
use curria::catalog::song_key::SongKey;
use curria::sets::{SetEntry, SetId};

use super::counts::songs;
use super::tag_songs::has_tag;

const MOST_TAGS: usize = 2;

/// Copies of one song count once throughout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistSummary {
    pub songs: usize,
    pub used_in_sets: usize,
    /// The sets with the most of these songs first.
    pub sets: Vec<SetUse>,
    /// The commonest tags, fully or partly, most common first.
    pub tags: Vec<String>,
}

/// A set, and how many of the songs it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetUse {
    pub id: SetId,
    pub name: String,
    pub songs: usize,
}

impl SetUse {
    /// `Sunday Wave (2)`.
    pub fn words(&self) -> String {
        format!("{} ({})", self.name, self.songs)
    }
}

impl ArtistSummary {
    pub fn of(listed: &[&ListedTrack], entries: &[SetEntry]) -> Self {
        let song_of: HashMap<TrackId, SongKey> = listed
            .iter()
            .map(|song| (song.track.id(), SongKey::of(&song.track)))
            .collect();
        let used: HashSet<&SongKey> = entries
            .iter()
            .flat_map(|entry| songs_used(entry, &song_of))
            .collect();
        Self {
            songs: song_of.values().collect::<HashSet<_>>().len(),
            used_in_sets: used.len(),
            sets: sets_using(entries, &song_of),
            tags: commonest_tags(listed, &song_of),
        }
    }

    /// `4 songs, 2 used in sets:`, which the sets follow, or `4 songs, not in
    /// a set yet`.
    pub fn opening_words(&self) -> String {
        let count = songs(self.songs);
        match self.used_in_sets {
            0 => format!("{count}, not in a set yet"),
            used => format!("{count}, {used} used in sets:"),
        }
    }
}

fn songs_used<'a>(
    entry: &SetEntry,
    song_of: &'a HashMap<TrackId, SongKey>,
) -> HashSet<&'a SongKey> {
    entry
        .songs
        .iter()
        .filter_map(|id| song_of.get(id))
        .collect()
}

fn sets_using(entries: &[SetEntry], song_of: &HashMap<TrackId, SongKey>) -> Vec<SetUse> {
    let mut sets: Vec<SetUse> = entries
        .iter()
        .map(|entry| SetUse {
            id: entry.id,
            name: entry.name.clone(),
            songs: songs_used(entry, song_of).len(),
        })
        .filter(|set| set.songs > 0)
        .collect();
    sets.sort_by_key(|set| std::cmp::Reverse(set.songs));
    sets
}

/// Equally common tags come by name, so the line does not change by itself.
fn commonest_tags(listed: &[&ListedTrack], song_of: &HashMap<TrackId, SongKey>) -> Vec<String> {
    let mut songs_with: HashMap<&str, HashSet<&SongKey>> = HashMap::new();
    for song in listed {
        let names = song.labels.iter().map(|label| label.name.as_str());
        for tag in names.filter(|tag| has_tag(song, tag)) {
            let key = &song_of[&song.track.id()];
            songs_with.entry(tag).or_default().insert(key);
        }
    }
    let mut tags: Vec<_> = songs_with.into_iter().collect();
    tags.sort_by_key(|(tag, songs)| (std::cmp::Reverse(songs.len()), *tag));
    tags.into_iter()
        .take(MOST_TAGS)
        .map(|(tag, _)| tag.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::{by, listed, with_fit, with_suggestion};

    fn budd(id: i64, title: &str) -> ListedTrack {
        let mut song = by(listed(id, &[]), "Harold Budd");
        song.track.tags.title = Some(title.into());
        song
    }

    fn entry(id: i64, name: &str, songs: &[i64]) -> SetEntry {
        SetEntry {
            id: SetId(id),
            name: name.into(),
            folder: None,
            song_count: songs.len(),
            length_secs: 0.0,
            songs: songs.iter().copied().map(TrackId).collect(),
        }
    }

    fn summary(songs: &[ListedTrack], entries: &[SetEntry]) -> ArtistSummary {
        ArtistSummary::of(&songs.iter().collect::<Vec<_>>(), entries)
    }

    fn set_words(summary: &ArtistSummary) -> Vec<String> {
        summary.sets.iter().map(SetUse::words).collect()
    }

    #[test]
    fn sets_with_the_most_of_the_songs_come_first() {
        let songs = [
            budd(1, "Little Heart"),
            budd(2, "Bismillah"),
            budd(3, "Juno"),
            budd(4, "Abandoned Cities"),
        ];

        let summary = summary(
            &songs,
            &[
                entry(1, "Friday", &[1, 90]),
                entry(2, "Sunday Wave", &[1, 2]),
                entry(3, "Morning", &[90]),
            ],
        );

        assert_eq!(summary.opening_words(), "4 songs, 2 used in sets:");
        assert_eq!(set_words(&summary), ["Sunday Wave (2)", "Friday (1)"]);
    }

    #[test]
    fn songs_in_no_set_are_not_in_a_set_yet() {
        let summary = summary(&[budd(1, "Juno")], &[entry(1, "Friday", &[90])]);

        assert_eq!(summary.opening_words(), "1 song, not in a set yet");
        assert!(summary.sets.is_empty());
    }

    #[test]
    fn copies_of_one_song_count_once() {
        let copies = [budd(1, "Juno"), budd(2, "JUNO")];

        let summary = summary(&copies, &[entry(1, "Friday", &[1, 2])]);

        assert_eq!((summary.songs, summary.used_in_sets), (1, 1));
        assert_eq!(set_words(&summary), ["Friday (1)"]);
    }

    #[test]
    fn the_two_commonest_tags_are_given_counting_partly_and_copies_once() {
        let songs = [
            with_fit(with_fit(budd(1, "Juno"), "STILL", 5), "FLOWING", 5),
            with_fit(with_fit(budd(2, "Bismillah"), "STILL", 3), "FLOWING", 5),
            with_fit(budd(3, "Little Heart"), "STILL", 5),
            with_fit(budd(4, "Abandoned Cities"), "LYRICAL", 5),
            with_fit(budd(5, "abandoned cities"), "LYRICAL", 5),
            with_fit(budd(6, "Abandoned Cities!"), "LYRICAL", 5),
        ];

        assert_eq!(summary(&songs, &[]).tags, ["STILL", "FLOWING"]);
    }

    #[test]
    fn a_tag_only_suggested_or_answered_no_is_not_given() {
        let songs = [
            with_suggestion(budd(1, "Juno"), "STILL"),
            with_fit(budd(2, "Bismillah"), "FLOWING", 1),
        ];

        assert!(summary(&songs, &[]).tags.is_empty());
    }
}
