//! The review after the first read of a music library: playlists, then
//! genres, then sounds. Nothing is applied until the user finishes.

use curria::catalog::TrackId;
use curria::{HomePlaylistId, PendingGenre, PendingPlaylist, PlaylistChoice, SoundTagCount};

use super::counts::counted;
use super::{Area, LibraryState};
use crate::workers::{QueryCommand, RequestId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStep {
    Playlists,
    Genres,
    Sounds,
}

/// What the user makes of a playlist or genre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseAs {
    TrainTag,
    Set,
    Ignore,
}

impl UseAs {
    pub fn name(self) -> &'static str {
        match self {
            Self::TrainTag => "Train tag",
            Self::Set => "Set",
            Self::Ignore => "Ignore",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemSource {
    Playlist(HomePlaylistId),
    Genre,
}

/// One playlist or genre token to decide on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewItem {
    pub source: ItemSource,
    pub name: String,
    pub songs: Vec<TrackId>,
    pub choice: Option<UseAs>,
}

/// Everything the user decided, ready to apply.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportDecisions {
    pub playlists: Vec<(HomePlaylistId, PlaylistChoice)>,
    /// Genre tokens, and whether each becomes a tag (else it is ignored).
    pub genres: Vec<(String, bool)>,
}

#[derive(Debug, Clone)]
pub struct ImportReview {
    step: ReviewStep,
    playlists: Vec<ReviewItem>,
    genres: Vec<ReviewItem>,
    selected: usize,
    examples_needed: usize,
    /// Words the listed names must hold; folders are part of a name.
    filter: String,
}

impl ImportReview {
    /// Playlists start on the guess; genres start undecided. With no
    /// playlists, the review opens on genres.
    pub fn new(
        playlists: Vec<PendingPlaylist>,
        genres: Vec<PendingGenre>,
        examples_needed: usize,
    ) -> Self {
        let playlists: Vec<ReviewItem> = playlists
            .into_iter()
            .map(|playlist| ReviewItem {
                source: ItemSource::Playlist(playlist.id),
                name: playlist.name,
                songs: playlist.songs,
                choice: Some(use_as(playlist.guess)),
            })
            .collect();
        let genres = genres
            .into_iter()
            .map(|genre| ReviewItem {
                source: ItemSource::Genre,
                name: genre.token,
                songs: genre.songs,
                choice: None,
            })
            .collect();
        let step = if playlists.is_empty() {
            ReviewStep::Genres
        } else {
            ReviewStep::Playlists
        };
        Self {
            step,
            playlists,
            genres,
            selected: 0,
            filter: String::new(),
            examples_needed,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.playlists.is_empty() && self.genres.is_empty()
    }

    pub fn step(&self) -> ReviewStep {
        self.step
    }

    /// The choices the open step offers, in key order.
    pub fn choices(&self) -> &'static [UseAs] {
        match self.step {
            ReviewStep::Playlists => &[UseAs::TrainTag, UseAs::Set, UseAs::Ignore],
            ReviewStep::Genres => &[UseAs::TrainTag, UseAs::Ignore],
            ReviewStep::Sounds => &[],
        }
    }

    pub fn items(&self) -> &[ReviewItem] {
        match self.step {
            ReviewStep::Playlists => &self.playlists,
            ReviewStep::Genres => &self.genres,
            ReviewStep::Sounds => &[],
        }
    }

    fn items_mut(&mut self) -> &mut [ReviewItem] {
        match self.step {
            ReviewStep::Playlists => &mut self.playlists,
            ReviewStep::Genres => &mut self.genres,
            ReviewStep::Sounds => &mut [],
        }
    }

    pub fn selected(&self) -> Option<&ReviewItem> {
        self.items().get(self.selected)
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    /// The places of the items listed, in order: playlists whose names hold
    /// the filter, or every genre.
    pub fn shown(&self) -> Vec<usize> {
        let filter = match self.step {
            ReviewStep::Playlists => self.filter.trim().to_lowercase(),
            _ => String::new(),
        };
        self.items()
            .iter()
            .enumerate()
            .filter(|(_, item)| item.name.to_lowercase().contains(&filter))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// List only items whose names hold `words`. Choices made are kept.
    pub fn set_filter(&mut self, words: &str) {
        self.filter = words.to_string();
        let shown = self.shown();
        if !shown.contains(&self.selected) {
            self.selected = shown.first().copied().unwrap_or(0);
        }
    }

    pub fn select(&mut self, index: usize) {
        if index < self.items().len() {
            self.selected = index;
        }
    }

    /// Choose for the item at `index`, then pick the next one.
    pub fn choose(&mut self, index: usize, choice: UseAs) {
        if !self.choices().contains(&choice) {
            return;
        }
        let Some(item) = self.items_mut().get_mut(index) else {
            return;
        };
        item.choice = Some(choice);
        let shown = self.shown();
        if let Some(next) = shown.into_iter().find(|shown| *shown > index) {
            self.selected = next;
        }
    }

    /// Keys 1, 2 and 3 choose for the selected item, in the order offered.
    pub fn press(&mut self, key: &str) -> bool {
        let Some(choice) = key
            .parse::<usize>()
            .ok()
            .and_then(|number| number.checked_sub(1))
            .and_then(|index| self.choices().get(index).copied())
        else {
            return false;
        };
        self.choose(self.selected, choice);
        true
    }

    /// Ignore every genre still undecided.
    pub fn ignore_all(&mut self) {
        for genre in self
            .genres
            .iter_mut()
            .filter(|genre| genre.choice.is_none())
        {
            genre.choice = Some(UseAs::Ignore);
        }
    }

    pub fn next(&mut self) {
        self.go(match self.step {
            ReviewStep::Playlists => ReviewStep::Genres,
            _ => ReviewStep::Sounds,
        });
    }

    pub fn back(&mut self) {
        self.go(match self.step {
            ReviewStep::Sounds => ReviewStep::Genres,
            _ => ReviewStep::Playlists,
        });
    }

    fn go(&mut self, step: ReviewStep) {
        self.step = step;
        self.selected = 0;
    }

    /// For an item trained as a tag with too few songs: "38 of 50".
    pub fn too_few(&self, item: &ReviewItem) -> Option<String> {
        let few = item.choice == Some(UseAs::TrainTag) && item.songs.len() < self.examples_needed;
        few.then(|| format!("{} of {}", item.songs.len(), self.examples_needed))
    }

    pub fn chosen(&self, choice: UseAs) -> Vec<&str> {
        self.playlists
            .iter()
            .chain(&self.genres)
            .filter(|item| item.choice == Some(choice))
            .map(|item| item.name.as_str())
            .collect()
    }

    pub fn undecided(&self) -> usize {
        self.playlists
            .iter()
            .chain(&self.genres)
            .filter(|item| item.choice.is_none())
            .count()
    }

    /// "Finish: 9 train tags, 4 sets", warning of what will be ignored.
    /// `Finish: 9 train tags, 4 sets, 2 sound tags`, with `sound_tags` the
    /// sound tags picked since the review opened.
    pub fn finish_words(&self, sound_tags: usize) -> String {
        let mut words = format!(
            "Finish: {}, {}, {}",
            counted(self.chosen(UseAs::TrainTag).len(), "train tag"),
            counted(self.chosen(UseAs::Set).len(), "set"),
            counted(sound_tags, "sound tag")
        );
        let undecided = self.undecided();
        if undecided > 0 {
            words.push_str(&format!(" ({undecided} undecided will be ignored)"));
        }
        words
    }

    /// Everything decided, with what is undecided ignored.
    pub fn decisions(&self) -> ImportDecisions {
        let decided = |item: &ReviewItem| item.choice.unwrap_or(UseAs::Ignore);
        ImportDecisions {
            playlists: self
                .playlists
                .iter()
                .filter_map(|item| match &item.source {
                    ItemSource::Playlist(id) => Some((id.clone(), playlist_choice(decided(item)))),
                    ItemSource::Genre => None,
                })
                .collect(),
            genres: self
                .genres
                .iter()
                .map(|item| (item.name.clone(), decided(item) == UseAs::TrainTag))
                .collect(),
        }
    }
}

impl LibraryState {
    pub fn import_review(&self) -> Option<&ImportReview> {
        self.import_review.as_ref()
    }

    /// Offer what the library holds that nobody has reviewed yet.
    pub fn open_import_review(&mut self) {
        self.navigation.open(Area::ImportReview);
        let request = self.take_request_id();
        self.import_request = Some(request);
        self.queries
            .send(QueryCommand::ListImportReview { request });
    }

    pub fn change_import_review(&mut self, change: impl FnOnce(&mut ImportReview)) {
        let Some(review) = &mut self.import_review else {
            return;
        };
        let step = review.step();
        change(review);
        if review.step() != step {
            self.leave_sound_line();
            self.suggest_sounds_if_shown();
        }
    }

    /// Apply every decision, ignoring what is undecided.
    pub fn finish_import_review(&mut self) {
        let Some(review) = self.import_review.take() else {
            return;
        };
        let undecided = review.undecided();
        if undecided > 0 {
            self.inform(format!(
                "{} ignored, as they were undecided",
                counted(undecided, "item")
            ));
        }
        let request = self.take_request_id();
        self.queries.send(QueryCommand::ApplyImportReview {
            request,
            decisions: review.decisions(),
        });
    }

    pub(super) fn import_to_review(
        &mut self,
        playlists: Vec<PendingPlaylist>,
        genres: Vec<PendingGenre>,
        examples_needed: usize,
    ) {
        let review = ImportReview::new(playlists, genres, examples_needed);
        if review.is_empty() {
            self.inform("Nothing in your music library is waiting to be reviewed.".into());
            self.navigation.open(Area::Library);
            return;
        }
        self.import_review = Some(review);
        self.sound_tags_before_import = self.saved_sound_tags();
    }

    /// The sound tags made since the review opened, oldest first.
    pub fn sound_tags_made_in_import(&self) -> Vec<&SoundTagCount> {
        self.saved_sound_tag_counts()
            .iter()
            .filter(|tag| !self.sound_tags_before_import.contains(&tag.term))
            .collect()
    }

    /// What finishing the review makes, sound tags picked during it included.
    pub fn import_finish_words(&self) -> Option<String> {
        let made = self.sound_tags_made_in_import().len();
        Some(self.import_review.as_ref()?.finish_words(made))
    }

    /// The review could not be listed: the error is shown, so go back.
    pub(super) fn import_review_failed(&mut self, request: RequestId) {
        if self.import_request == Some(request) {
            self.import_request = None;
            self.navigation.open(Area::Library);
        }
    }

    pub(super) fn import_reviewed(&mut self) {
        self.inform("Your playlists and genres are in curria.".into());
        self.navigation.open(Area::Library);
        self.refresh_after_catalog_change();
        self.refresh_readiness();
        self.open_latest_set();
    }
}

fn use_as(guess: PlaylistChoice) -> UseAs {
    match guess {
        PlaylistChoice::Tag => UseAs::TrainTag,
        PlaylistChoice::Set => UseAs::Set,
        PlaylistChoice::Ignored => UseAs::Ignore,
    }
}

fn playlist_choice(choice: UseAs) -> PlaylistChoice {
    match choice {
        UseAs::TrainTag => PlaylistChoice::Tag,
        UseAs::Set => PlaylistChoice::Set,
        UseAs::Ignore => PlaylistChoice::Ignored,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curria::catalog::home::PlaylistKind;

    fn playlist(name: &str, songs: i64, guess: PlaylistChoice) -> PendingPlaylist {
        PendingPlaylist {
            id: HomePlaylistId(name.into()),
            name: name.into(),
            kind: PlaylistKind::Playlist,
            songs: (0..songs).map(TrackId).collect(),
            guess,
        }
    }

    fn genre(token: &str, songs: i64) -> PendingGenre {
        PendingGenre {
            token: token.into(),
            songs: (0..songs).map(TrackId).collect(),
        }
    }

    fn review() -> ImportReview {
        ImportReview::new(
            vec![
                playlist("Peak Tech", 80, PlaylistChoice::Tag),
                playlist("Sunday Wave", 18, PlaylistChoice::Set),
            ],
            vec![
                genre("Tribal", 42),
                genre("Electronic", 300),
                genre("Deep", 7),
            ],
            50,
        )
    }

    #[test]
    fn a_number_key_chooses_and_picks_the_next_item() {
        let mut review = review();

        review.press("2");

        assert_eq!(review.items()[0].choice, Some(UseAs::Set));
        assert_eq!(review.selected_index(), 1);
    }

    #[test]
    fn genres_offer_only_train_tag_and_ignore() {
        let mut review = review();
        review.next();

        let chose_a_third = review.press("3");

        assert!(!chose_a_third);
        assert_eq!(review.items()[0].choice, None);
    }

    #[test]
    fn a_tag_with_too_few_songs_says_how_many_it_needs() {
        let mut review = review();
        review.next();

        review.press("1");

        assert_eq!(
            review.too_few(&review.items()[0]).as_deref(),
            Some("42 of 50")
        );
    }

    #[test]
    fn finishing_says_and_ignores_what_is_undecided() {
        let mut review = review();
        review.next();
        review.press("1");

        let words = review.finish_words(2);
        let decisions = review.decisions();

        assert_eq!(
            words,
            "Finish: 2 train tags, 1 set, 2 sound tags (2 undecided will be ignored)"
        );
        assert_eq!(
            decisions.genres,
            [
                ("Tribal".to_string(), true),
                ("Electronic".to_string(), false),
                ("Deep".to_string(), false)
            ]
        );
    }

    #[test]
    fn a_filter_lists_only_matching_playlists_and_keeps_choices() {
        let mut review = review();
        review.press("2");

        review.set_filter("peak");

        assert_eq!(review.shown(), [0]);
        assert_eq!(review.items()[0].choice, Some(UseAs::Set));
    }

    #[test]
    fn choosing_in_a_filtered_list_picks_the_next_one_shown() {
        let mut review = ImportReview::new(
            vec![
                playlist("Deep/One", 5, PlaylistChoice::Tag),
                playlist("Peak/Two", 5, PlaylistChoice::Tag),
                playlist("Deep/Three", 5, PlaylistChoice::Tag),
            ],
            vec![],
            50,
        );
        review.set_filter("deep");

        review.press("1");

        assert_eq!(review.selected_index(), 2);
    }
}
