use curria::ListedTrack;
use curria::song_tempo::ShownTempo;
use curria::catalog::{Label, TrackId};

pub const SHAPE_PARTS: usize = curria::features::INTENSITY_PARTS;

#[derive(Debug, Clone, PartialEq)]
pub struct TrackRow {
    pub id: TrackId,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub tags: Vec<RowTag>,
    pub suggestion: Option<Suggestion>,
    pub intensity: Option<[f32; SHAPE_PARTS]>,
    pub key: String,
    pub tempo: Option<ShownTempo>,
    pub duration_secs: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowTag {
    pub name: String,
    pub partly: bool,
}

impl RowTag {
    pub fn words(&self) -> String {
        if self.partly {
            format!("partly {}", self.name)
        } else {
            self.name.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub tag: String,
    pub provisional: bool,
}

impl TrackRow {
    pub fn of(listed: &ListedTrack) -> Self {
        Self {
            id: listed.track.id(),
            path: listed.track.path().to_string(),
            title: listed.track.display_title().to_string(),
            artist: listed.track.tags.artist.clone().unwrap_or_default(),
            tags: tags_of(listed),
            suggestion: suggestion_of(listed),
            intensity: listed.intensity.map(|curve| *curve.parts()),
            key: listed
                .camelot
                .clone()
                .or_else(|| listed.track.tags.key.clone())
                .unwrap_or_default(),
            tempo: listed.tempo,
            duration_secs: listed.track.source.duration_secs,
        }
    }

    pub fn overall_intensity(&self) -> Option<f32> {
        self.intensity
            .map(|parts| parts.iter().sum::<f32>() / SHAPE_PARTS as f32)
    }

    /// "124", "~84" when measured, or nothing when the tempo is unknown.
    pub fn tempo_words(&self) -> String {
        self.tempo.map(|tempo| tempo.words()).unwrap_or_default()
    }

    pub fn bpm(&self) -> Option<f64> {
        self.tempo.map(|tempo| tempo.bpm)
    }

    /// The two tags a table row has room for: the song's own, those it fully
    /// has first, then the suggestion if room is left.
    pub fn top_tags(&self) -> Vec<RowTag> {
        let mut tags = self.tags.clone();
        tags.sort_by_key(|tag| tag.partly);
        let suggested = self.suggestion.as_ref().map(|suggestion| RowTag {
            name: suggestion.tag.clone(),
            partly: false,
        });
        tags.into_iter().chain(suggested).take(2).collect()
    }

    /// The two tags as `top_tags`, but with `first` leading when the song has
    /// it.
    pub fn top_tags_from(&self, first: &str) -> Vec<RowTag> {
        let mut tags = self.tags.clone();
        tags.sort_by_key(|tag| (tag.name != first, tag.partly));
        tags.truncate(2);
        tags
    }

    pub fn length(&self) -> String {
        self.duration_secs.map(format_length).unwrap_or_default()
    }

    /// "STILL?", or "also STILL?" beside a tag the song already has.
    pub fn suggestion_words(&self) -> Option<String> {
        let suggestion = self.suggestion.as_ref()?;
        Some(format!("{}{}?", self.also(), suggestion.tag))
    }

    pub fn question(&self) -> Option<String> {
        let suggestion = self.suggestion.as_ref()?;
        Some(format!("Does it {}feel {}?", self.also(), suggestion.tag))
    }

    fn also(&self) -> &'static str {
        if self.tags.is_empty() { "" } else { "also " }
    }

    pub fn has_tag(&self, name: &str) -> bool {
        self.tags
            .iter()
            .any(|tag| tag.name.eq_ignore_ascii_case(name))
    }
}

fn tags_of(listed: &ListedTrack) -> Vec<RowTag> {
    listed
        .labels
        .iter()
        .filter(|label| label.is_positive() || label.is_partly())
        .map(|label| RowTag {
            name: label.name.clone(),
            partly: label.is_partly(),
        })
        .collect()
}

fn suggestion_of(listed: &ListedTrack) -> Option<Suggestion> {
    let score = |label: &Label| {
        listed
            .scores
            .get(&label.name)
            .map_or(0.0, |score| score.score)
    };
    listed
        .labels
        .iter()
        .filter(|label| label.fit.is_none() && label.belongs())
        .max_by(|a, b| score(a).total_cmp(&score(b)))
        .map(|label| Suggestion {
            tag: label.name.clone(),
            provisional: listed.is_provisional_suggestion(label),
        })
}

fn format_length(secs: f64) -> String {
    let whole = secs.round() as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::{listed, with_fit, with_score, with_suggestion};

    #[test]
    fn a_rated_tag_is_shown_as_a_tag() {
        let track = with_fit(listed(1, &[]), "STILL", 5);

        let row = TrackRow::of(&track);

        assert_eq!(
            row.tags,
            vec![RowTag {
                name: "STILL".into(),
                partly: false
            }]
        );
    }

    #[test]
    fn a_partly_tag_is_shown_as_partly() {
        let track = with_fit(listed(1, &[]), "STILL", 3);

        let row = TrackRow::of(&track);

        assert_eq!(
            row.tags,
            vec![RowTag {
                name: "STILL".into(),
                partly: true
            }]
        );
    }

    #[test]
    fn a_tag_the_user_rejected_is_not_shown() {
        let track = with_fit(listed(1, &[]), "STILL", 1);

        let row = TrackRow::of(&track);

        assert!(row.tags.is_empty());
    }

    #[test]
    fn an_unrated_suggestion_is_shown_apart_from_the_tags() {
        let track = with_score(
            with_suggestion(listed(1, &[]), "STILL"),
            "STILL",
            0.8,
            false,
        );

        let row = TrackRow::of(&track);

        assert!(row.tags.is_empty());
        assert_eq!(
            row.suggestion,
            Some(Suggestion {
                tag: "STILL".into(),
                provisional: false
            })
        );
    }

    #[test]
    fn a_suggestion_from_a_model_not_ready_is_provisional() {
        let track = with_score(with_suggestion(listed(1, &[]), "STILL"), "STILL", 0.8, true);

        let row = TrackRow::of(&track);

        assert_eq!(
            row.suggestion,
            Some(Suggestion {
                tag: "STILL".into(),
                provisional: true
            })
        );
    }

    #[test]
    fn the_highest_scored_suggestion_is_the_one_shown() {
        let track = with_suggestion(with_suggestion(listed(1, &[]), "STILL"), "FLOWING");
        let track = with_score(
            with_score(track, "STILL", 0.4, false),
            "FLOWING",
            0.9,
            false,
        );

        let row = TrackRow::of(&track);

        assert_eq!(
            row.suggestion.map(|suggestion| suggestion.tag),
            Some("FLOWING".into())
        );
    }

    #[test]
    fn a_row_shows_the_songs_own_tags_before_a_suggestion() {
        let track = with_fit(with_fit(listed(1, &[]), "LYRICAL", 3), "FLOWING", 5);
        let track = with_suggestion(track, "STILL");

        let names: Vec<_> = TrackRow::of(&track)
            .top_tags()
            .into_iter()
            .map(|tag| tag.name)
            .collect();

        assert_eq!(names, ["FLOWING", "LYRICAL"]);
    }

    #[test]
    fn a_song_with_one_tag_shows_its_suggestion_beside_it() {
        let track = with_suggestion(with_fit(listed(1, &[]), "FLOWING", 5), "STILL");

        let names: Vec<_> = TrackRow::of(&track)
            .top_tags()
            .into_iter()
            .map(|tag| tag.name)
            .collect();

        assert_eq!(names, ["FLOWING", "STILL"]);
    }

    #[test]
    fn a_song_with_no_measured_intensity_has_no_shape() {
        let row = TrackRow::of(&listed(1, &[]));

        assert_eq!(row.intensity, None);
    }

    #[test]
    fn the_length_is_minutes_and_seconds() {
        let mut track = listed(1, &[]);
        track.track.source.duration_secs = Some(367.4);

        assert_eq!(TrackRow::of(&track).length(), "6:07");
    }

    #[test]
    fn a_song_of_unknown_length_shows_none() {
        assert_eq!(TrackRow::of(&listed(1, &[])).length(), "");
    }

    #[test]
    fn a_suggestion_beside_a_tag_asks_whether_it_also_fits() {
        let row = TrackRow::of(&with_suggestion(
            with_fit(listed(1, &[]), "FLOWING", 5),
            "STILL",
        ));

        assert_eq!(row.suggestion_words(), Some("also STILL?".into()));
        assert_eq!(row.question(), Some("Does it also feel STILL?".into()));
    }

    #[test]
    fn a_suggestion_for_an_untagged_song_does_not_say_also() {
        let row = TrackRow::of(&with_suggestion(listed(1, &[]), "STILL"));

        assert_eq!(row.suggestion_words(), Some("STILL?".into()));
        assert_eq!(row.question(), Some("Does it feel STILL?".into()));
    }
}
