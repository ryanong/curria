use curria::ListedTrack;

use super::super::tag_songs::has_tag;

/// The most letters of a tag shown while its filter is on.
const LONGEST_NAME: usize = 12;

/// How many of the chosen tags a song needs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TagMatch {
    #[default]
    All,
    Any,
}

impl TagMatch {
    pub const BOTH: [Self; 2] = [Self::All, Self::Any];

    pub fn name(self) -> &'static str {
        match self {
            Self::All => "Has all of these",
            Self::Any => "Has any of these",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TagFilter {
    personal: Vec<String>,
    sounds: Vec<String>,
    no_personal_tag: bool,
    matching: TagMatch,
}

impl TagFilter {
    pub fn is_on(&self) -> bool {
        self.no_personal_tag || !self.personal.is_empty() || !self.sounds.is_empty()
    }

    pub fn has_personal(&self, tag: &str) -> bool {
        self.personal.iter().any(|chosen| chosen == tag)
    }

    pub fn has_sound(&self, term: &str) -> bool {
        self.sounds.iter().any(|chosen| chosen == term)
    }

    pub fn wants_no_personal_tag(&self) -> bool {
        self.no_personal_tag
    }

    pub fn matching(&self) -> TagMatch {
        self.matching
    }

    pub fn match_by(&mut self, matching: TagMatch) {
        self.matching = matching;
    }

    /// Choose the tag, or drop it when chosen.
    pub fn choose_personal(&mut self, tag: &str) {
        add_or_drop(&mut self.personal, tag);
        self.no_personal_tag = false;
    }

    pub fn choose_sound(&mut self, term: &str) {
        add_or_drop(&mut self.sounds, term);
    }

    pub fn choose_no_personal_tag(&mut self) {
        self.no_personal_tag = !self.no_personal_tag;
        self.personal.clear();
    }

    pub fn tag_renamed(&mut self, from: &str, to: &str) {
        if !self.has_personal(from) {
            return;
        }
        self.tag_deleted(from);
        if !self.has_personal(to) {
            self.personal.push(to.to_string());
        }
    }

    pub fn tag_deleted(&mut self, tag: &str) {
        self.personal.retain(|chosen| chosen != tag);
    }

    /// Drop the sound tags that are no longer saved.
    pub fn keep_sounds(&mut self, saved: &[String]) {
        self.sounds.retain(|chosen| saved.contains(chosen));
    }

    pub fn keeps(&self, song: &ListedTrack) -> bool {
        if !self.is_on() {
            return true;
        }
        let untagged = self.no_personal_tag.then(|| has_no_personal_tag(song));
        let mut answers = untagged
            .into_iter()
            .chain(self.personal.iter().map(|tag| has_tag(song, tag)))
            .chain(
                self.sounds
                    .iter()
                    .map(|term| song.sound_tags.contains(term)),
            );
        match self.matching {
            TagMatch::All => answers.all(|has_it| has_it),
            TagMatch::Any => answers.any(|has_it| has_it),
        }
    }

    /// "FLOWING", or "FLOWING +2" with others.
    pub fn words(&self) -> String {
        let untagged = self.no_personal_tag.then_some("No tag");
        let names = self.personal.iter().chain(&self.sounds).map(String::as_str);
        let mut chosen = untagged.into_iter().chain(names);
        let Some(first) = chosen.next() else {
            return "Any tag".into();
        };
        match chosen.count() {
            0 => shortened(first),
            others => format!("{} +{others}", shortened(first)),
        }
    }
}

/// Short enough for the row of filters.
fn shortened(name: &str) -> String {
    if name.chars().count() <= LONGEST_NAME {
        return name.to_string();
    }
    let kept: String = name.chars().take(LONGEST_NAME - 1).collect();
    format!("{}…", kept.trim_end())
}

fn has_no_personal_tag(song: &ListedTrack) -> bool {
    !song.labels.iter().any(|label| has_tag(song, &label.name))
}

fn add_or_drop(chosen: &mut Vec<String>, name: &str) {
    match chosen.iter().position(|known| known == name) {
        Some(place) => {
            chosen.remove(place);
        }
        None => chosen.push(name.to_string()),
    }
}
