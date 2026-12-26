//! Finding songs and sets by name: titles, artists and set names, forgiving
//! typos, ignoring case, accents and punctuation.

use std::collections::HashSet;

use crate::catalog::TrackId;
use crate::search::query::{ParsedQuery, Unwanted};
use crate::sets::SetId;

/// Typed words this long may also meet two neighbouring name words joined,
/// so "skyburial" meets "Sky Burial". Shorter words would meet too much.
const SHORTEST_JOINED_WORD: usize = 6;

/// What a name belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NameSubject {
    Set(SetId),
    Song(TrackId),
}

/// Where in a name a word sits, best first: a match on the title's first
/// word ranks above one later in the title, and both above the artist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    TitleStart,
    Title,
    Artist,
}

impl Place {
    fn in_title(index: usize) -> Self {
        match index {
            0 => Self::TitleStart,
            _ => Self::Title,
        }
    }

    fn weight(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone)]
struct NameWord {
    text: String,
    place: Place,
}

/// How well a typed word met a name: fewest typos, then best place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Meeting {
    typos: usize,
    place: Place,
}

/// A song's or set's name, folded once so each search only compares words.
/// A set's name counts as a title.
#[derive(Debug, Clone)]
pub struct FoldedName {
    pub subject: NameSubject,
    text: FoldedText,
}

/// The words of a name, folded.
#[derive(Debug, Clone)]
struct FoldedText {
    sort_key: String,
    title: Vec<String>,
    words: Vec<NameWord>,
    joined_pairs: Vec<NameWord>,
}

impl FoldedName {
    pub fn song(id: TrackId, title: &str, artist: &str) -> Self {
        Self::from_parts(NameSubject::Song(id), fold_words(title), fold_words(artist))
    }

    pub fn set(id: SetId, name: &str) -> Self {
        Self::from_parts(NameSubject::Set(id), fold_words(name), Vec::new())
    }

    fn from_parts(subject: NameSubject, title: Vec<String>, artist: Vec<String>) -> Self {
        Self {
            subject,
            text: FoldedText::new(title, artist),
        }
    }

    fn is_set(&self) -> bool {
        matches!(self.subject, NameSubject::Set(_))
    }
}

impl FoldedText {
    fn new(title: Vec<String>, artist: Vec<String>) -> Self {
        let title_words = placed(&title, Place::in_title);
        let artist_words = placed(&artist, |_| Place::Artist);
        let joined_pairs = joined_pairs(&title_words)
            .into_iter()
            .chain(joined_pairs(&artist_words))
            .collect();
        Self {
            sort_key: [title.as_slice(), artist.as_slice()].concat().join(" "),
            title,
            words: [title_words, artist_words].concat(),
            joined_pairs,
        }
    }

    fn contains_phrase(&self, phrase: &[String]) -> bool {
        !phrase.is_empty()
            && self
                .words
                .windows(phrase.len())
                .any(|window| window.iter().map(|word| &word.text).eq(phrase))
    }

    /// The best meeting of `typed` with one of this name's words.
    fn meeting(&self, typed: &str) -> Option<Meeting> {
        let joined = if typed.chars().count() >= SHORTEST_JOINED_WORD {
            self.joined_pairs.as_slice()
        } else {
            &[]
        };
        self.words
            .iter()
            .chain(joined)
            .filter_map(|word| {
                let typos = typos_between(typed, &word.text)?;
                Some(Meeting {
                    typos,
                    place: word.place,
                })
            })
            .min()
    }

    /// How well every wanted word meets the name, summed.
    fn standing(&self, wanted: &[String]) -> Option<Standing> {
        if wanted.is_empty() {
            return None;
        }
        let standing = Standing {
            not_whole_title: self.title != wanted,
            ..Standing::default()
        };
        wanted
            .iter()
            .map(|typed| self.meeting(typed))
            .try_fold(standing, |standing, meeting| Some(standing.with(meeting?)))
    }
}

/// The names matching every word of `typed`, best first as `NameSearch` ranks
/// titles, by their index in `names`.
pub fn closest_names<'a>(typed: &str, names: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    let wanted = fold_words(typed);
    let mut matches: Vec<(Standing, String, usize)> = names
        .into_iter()
        .enumerate()
        .filter_map(|(index, name)| {
            let text = FoldedText::new(fold_words(name), Vec::new());
            Some((text.standing(&wanted)?, text.sort_key, index))
        })
        .collect();
    matches.sort();
    matches.into_iter().map(|(_, _, index)| index).collect()
}

/// A song or set whose name matches every wanted word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameHit {
    pub subject: NameSubject,
    pub typos: usize,
}

/// A query's wanted words matched against names, with its unwanted terms
/// leaving names out.
#[derive(Debug, Clone, Default)]
pub struct NameSearch {
    wanted: Vec<String>,
    unwanted_phrases: Vec<Vec<String>>,
    unwanted_tracks: HashSet<TrackId>,
}

impl NameSearch {
    /// `unwanted_tracks` are the songs holding an unwanted tag or sound tag,
    /// as a `SearchReport`'s `unwanted_tracks` gives them.
    pub fn new(
        query: &ParsedQuery,
        unwanted: &[Unwanted],
        unwanted_tracks: HashSet<TrackId>,
    ) -> Self {
        let unwanted_phrases = unwanted
            .iter()
            .filter_map(|term| match term {
                Unwanted::Sound(sound) => Some(fold_words(sound)),
                Unwanted::Tag(_) | Unwanted::SoundTag(_) => None,
            })
            .collect();
        Self {
            wanted: fold_words(&query.wanted),
            unwanted_phrases,
            unwanted_tracks,
        }
    }

    /// The matching names: fewest typos first, then titles that are exactly
    /// the query, then matched in the title before the artist and at the
    /// title's start before later, then sets
    /// before songs, then by name.
    pub fn run(&self, names: &[FoldedName]) -> Vec<NameHit> {
        let mut matches: Vec<(&FoldedName, Standing)> = names
            .iter()
            .filter(|name| !self.leaves_out(name))
            .filter_map(|name| Some((name, name.text.standing(&self.wanted)?)))
            .collect();
        matches.sort_by(|(a, a_standing), (b, b_standing)| {
            a_standing
                .cmp(b_standing)
                .then_with(|| b.is_set().cmp(&a.is_set()))
                .then_with(|| a.text.sort_key.cmp(&b.text.sort_key))
        });
        matches
            .into_iter()
            .map(|(name, standing)| NameHit {
                subject: name.subject,
                typos: standing.typos,
            })
            .collect()
    }

    fn leaves_out(&self, name: &FoldedName) -> bool {
        let unwanted_track = match name.subject {
            NameSubject::Song(id) => self.unwanted_tracks.contains(&id),
            NameSubject::Set(_) => false,
        };
        unwanted_track
            || self
                .unwanted_phrases
                .iter()
                .any(|phrase| name.text.contains_phrase(phrase))
    }
}

/// A whole name's typos, then whether the title is exactly the query, then
/// how far from the title's start its words met. Fields compare in order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Standing {
    typos: usize,
    not_whole_title: bool,
    places: usize,
}

impl Standing {
    fn with(self, meeting: Meeting) -> Self {
        Self {
            typos: self.typos + meeting.typos,
            places: self.places + meeting.place.weight(),
            ..self
        }
    }
}

/// `text` as plain ASCII lowercase words, with punctuation dropped inside
/// words: "AC/DC" becomes "acdc".
pub fn fold_words(text: &str) -> Vec<String> {
    deunicode::deunicode(text)
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn placed(words: &[String], place: impl Fn(usize) -> Place) -> Vec<NameWord> {
    words
        .iter()
        .enumerate()
        .map(|(index, text)| NameWord {
            text: text.clone(),
            place: place(index),
        })
        .collect()
}

/// Neighbouring words joined, each placed where its first word is.
fn joined_pairs(words: &[NameWord]) -> Vec<NameWord> {
    words
        .windows(2)
        .map(|pair| NameWord {
            text: format!("{}{}", pair[0].text, pair[1].text),
            place: pair[0].place,
        })
        .collect()
}

/// `None` when `typed` is too far from `word`. Starting a word costs nothing.
fn typos_between(typed: &str, word: &str) -> Option<usize> {
    if word.starts_with(typed) {
        return Some(0);
    }
    let typos = strsim::osa_distance(typed, word);
    (typos <= typos_allowed(typed)).then_some(typos)
}

fn typos_allowed(typed: &str) -> usize {
    match typed.chars().count() {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: i64, title: &str, artist: &str) -> FoldedName {
        FoldedName::song(TrackId(id), title, artist)
    }

    fn search(query: &str, names: &[FoldedName]) -> Vec<NameSubject> {
        search_leaving_out(query, &[], HashSet::new(), names)
    }

    fn search_leaving_out(
        query: &str,
        unwanted: &[Unwanted],
        unwanted_tracks: HashSet<TrackId>,
        names: &[FoldedName],
    ) -> Vec<NameSubject> {
        NameSearch::new(&ParsedQuery::parse(query), unwanted, unwanted_tracks)
            .run(names)
            .into_iter()
            .map(|hit| hit.subject)
            .collect()
    }

    #[test]
    fn folding_drops_accents_case_and_punctuation() {
        assert_eq!(fold_words("Ólafur"), vec!["olafur"]);
        assert_eq!(fold_words("AC/DC"), vec!["acdc"]);
    }

    #[test]
    fn a_long_word_meets_two_name_words_joined() {
        let names = [song(1, "Sky Burial", "")];

        assert_eq!(
            search("skyburial", &names),
            vec![NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn title_and_artist_match_together() {
        let names = [song(1, "Orion II", "Peter Sandberg")];

        assert_eq!(
            search("sandberg orion", &names),
            vec![NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn accents_and_punctuation_are_ignored_when_searching() {
        let names = [
            song(1, "Saman", "Ólafur Arnalds"),
            song(2, "Thunder", "AC/DC"),
        ];

        assert_eq!(
            search("olafur", &names),
            vec![NameSubject::Song(TrackId(1))]
        );
        assert_eq!(search("acdc", &names), vec![NameSubject::Song(TrackId(2))]);
    }

    #[test]
    fn every_wanted_word_must_match() {
        let names = [song(1, "Piano Sketch", "")];

        assert!(search("calm piano", &names).is_empty());
    }

    #[test]
    fn a_set_matches_by_its_name() {
        let names = [FoldedName::set(SetId(7), "Sunday Wave")];

        assert_eq!(search("sunday", &names), vec![NameSubject::Set(SetId(7))]);
    }

    #[test]
    fn one_typo_is_forgiven_in_a_word_of_four_to_seven_letters() {
        let names = [song(1, "Jarabi", "Ballaké Sissoko")];

        assert_eq!(
            search("sisoko", &names),
            vec![NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn swapped_letters_count_as_one_typo() {
        let names = [song(1, "Saman", "Ólafur Arnalds")];

        assert_eq!(
            search("arnlads", &names),
            vec![NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn short_words_forgive_no_typo() {
        let names = [song(1, "Dug", "")];

        assert!(search("dub", &names).is_empty());
    }

    #[test]
    fn exact_matches_come_before_typo_matches() {
        let names = [song(1, "Two", "Mila"), song(2, "One", "Mira")];

        assert_eq!(
            search("mira", &names),
            vec![NameSubject::Song(TrackId(2)), NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn a_title_match_comes_before_an_artist_match() {
        let names = [
            song(1, "Echoes", "Home Sweet"),
            song(2, "Going Home", "Mira"),
        ];

        assert_eq!(
            search("home", &names),
            vec![NameSubject::Song(TrackId(2)), NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn a_match_on_the_titles_first_word_comes_first() {
        let names = [song(1, "Going Home", ""), song(2, "Home Is", "")];

        assert_eq!(
            search("home", &names),
            vec![NameSubject::Song(TrackId(2)), NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn a_title_that_is_exactly_the_query_comes_first() {
        let names = [
            song(1, "Home Is", "Jacob Collier"),
            song(2, "Home", "Stan Kolev"),
        ];

        assert_eq!(
            search("home", &names),
            vec![NameSubject::Song(TrackId(2)), NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn fewer_typos_still_come_before_a_better_place() {
        let names = [song(1, "Mila", ""), song(2, "Echoes", "Mira")];

        assert_eq!(
            search("mira", &names),
            vec![NameSubject::Song(TrackId(2)), NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn a_set_comes_before_an_equally_good_song() {
        let names = [
            song(1, "Sunday Best", ""),
            FoldedName::set(SetId(7), "Sunday Wave"),
        ];

        assert_eq!(
            search("sunday", &names),
            vec![NameSubject::Set(SetId(7)), NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn an_unwanted_word_leaves_out_names_containing_it() {
        let names = [song(1, "Orion II", ""), song(2, "Orion II (Remix)", "")];
        let unwanted = [Unwanted::Sound("remix".into())];

        assert_eq!(
            search_leaving_out("orion -remix", &unwanted, HashSet::new(), &names),
            vec![NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn an_unwanted_word_forgives_no_typo() {
        let names = [song(1, "Drums", "Max")];
        let unwanted = [Unwanted::Sound("mix".into())];

        assert_eq!(
            search_leaving_out("drums -mix", &unwanted, HashSet::new(), &names),
            vec![NameSubject::Song(TrackId(1))]
        );
    }

    #[test]
    fn an_unwanted_tag_leaves_out_its_songs() {
        let names = [song(1, "Drums One", ""), song(2, "Drums Two", "")];
        let unwanted = [Unwanted::Tag("STILL".into())];

        assert_eq!(
            search_leaving_out(
                "drums -STILL",
                &unwanted,
                HashSet::from([TrackId(2)]),
                &names
            ),
            vec![NameSubject::Song(TrackId(1))]
        );
    }
}
