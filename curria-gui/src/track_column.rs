use std::cmp::Ordering;

use curria::ListedTrack;

/// A column of the track table: what it shows for a track, and how it sorts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackColumn {
    Title,
    Artist,
    Bpm,
    Labels,
    TopPrediction,
}

impl TrackColumn {
    pub const ALL: [TrackColumn; 5] =
        [Self::Title, Self::Artist, Self::Bpm, Self::Labels, Self::TopPrediction];

    pub fn key(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Artist => "artist",
            Self::Bpm => "bpm",
            Self::Labels => "labels",
            Self::TopPrediction => "top_prediction",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Bpm => "BPM",
            Self::Labels => "Labels",
            Self::TopPrediction => "Top prediction",
        }
    }

    pub fn text(self, listed: &ListedTrack) -> String {
        match self {
            Self::Title => listed.track.display_title().to_string(),
            Self::Artist => listed.track.tags.artist.clone().unwrap_or_default(),
            Self::Bpm => listed.track.tags.bpm.map(|bpm| format!("{bpm:.1}")).unwrap_or_default(),
            Self::Labels => label_names(listed),
            Self::TopPrediction => top_prediction(listed)
                .map(|(label, score)| format!("{label} {:.0}%", score * 100.0))
                .unwrap_or_default(),
        }
    }

    /// Numbers sort as numbers; tracks without a value sort first.
    pub fn compare(self, a: &ListedTrack, b: &ListedTrack) -> Ordering {
        match self {
            Self::Bpm => a.track.tags.bpm.partial_cmp(&b.track.tags.bpm).unwrap_or(Ordering::Equal),
            Self::TopPrediction => {
                let score = |listed| top_prediction(listed).map(|(_, score)| score);
                score(a).partial_cmp(&score(b)).unwrap_or(Ordering::Equal)
            }
            _ => self.text(a).to_lowercase().cmp(&self.text(b).to_lowercase()),
        }
    }
}

fn label_names(listed: &ListedTrack) -> String {
    let names: Vec<&str> = listed.labels.iter().map(|label| label.name.as_str()).collect();
    names.join(", ")
}

/// The label the latest model scored highest for this track.
fn top_prediction(listed: &ListedTrack) -> Option<(&str, f64)> {
    listed
        .scores
        .iter()
        .map(|(label, score)| (label.as_str(), score.score))
        .max_by(|a, b| a.1.total_cmp(&b.1))
}
